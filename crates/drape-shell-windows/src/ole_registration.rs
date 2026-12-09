//! Thread-bound OLE registration; the UI retains ownership of its window.

use std::{marker::PhantomData, rc::Rc};

/// Opaque borrowed window identity, never an owned native resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowId(pub usize);

/// Registration seam for an apartment-bound backend or an in-memory fake.
///
/// A failed registration must leave no registration owned by this client.
/// A failed revocation must permit a later retry. Implementations must not panic
/// during cleanup and must never destroy the borrowed window.
pub trait DropTargetApi {
    type Error;

    fn register(&mut self, window: WindowId) -> Result<(), Self::Error>;
    fn revoke(&mut self, window: WindowId) -> Result<(), Self::Error>;
}

/// Owns a registration, borrowing the window until successful detach or drop.
///
/// Call `detach` and check its result before destroying the window or shutting
/// down OLE. Drop is best-effort cleanup; it cannot report a revoke failure.
#[must_use = "Keep the registration alive until the window is detached"]
pub struct DropTargetRegistration<A: DropTargetApi> {
    api: A,
    window: Option<WindowId>,
    // Even a Send backend must be registered and revoked on the same STA.
    _owning_thread: PhantomData<Rc<()>>,
}

impl<A: DropTargetApi> DropTargetRegistration<A> {
    /// Registers once; existing toolkit registrations remain the backend's error.
    ///
    /// # Errors
    /// Returns the backend error without constructing a registration owner.
    pub fn register(mut api: A, window: WindowId) -> Result<Self, A::Error> {
        api.register(window)?;
        Ok(Self {
            api,
            window: Some(window),
            _owning_thread: PhantomData,
        })
    }

    /// Revokes an active registration; repeated successful detaches do nothing.
    ///
    /// # Errors
    /// On failure, retains the registration for retry. The caller must keep the
    /// borrowed window and OLE apartment alive until cleanup succeeds.
    pub fn detach(&mut self) -> Result<(), A::Error> {
        if let Some(window) = self.window {
            self.api.revoke(window)?;
            self.window = None;
        }
        Ok(())
    }
}

impl<A: DropTargetApi> Drop for DropTargetRegistration<A> {
    fn drop(&mut self) {
        let _ = self.detach();
    }
}

#[cfg(windows)]
pub use native::WindowsDropTargetRegistration;

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::{DropTargetApi, DropTargetRegistration, WindowId};
    use windows::Win32::{
        Foundation::HWND,
        System::Ole::{IDropTarget, RegisterDragDrop, RevokeDragDrop},
    };

    /// Native registration for a caller-owned HWND and caller-provided target.
    /// This type is neither Send nor Sync and never destroys the HWND.
    pub struct WindowsDropTargetRegistration {
        registration: DropTargetRegistration<WindowsOleApi>,
    }

    impl WindowsDropTargetRegistration {
        /// Registers without initializing or uninitializing OLE.
        ///
        /// # Safety
        /// The caller must have initialized OLE on the current owning STA (using
        /// OleInitialize, not merely CoInitializeEx), with a running message pump.
        /// `window` must be a live, UI-owned window on that thread. Keep the HWND
        /// and OLE apartment alive through successful detach or drop, and do not
        /// independently revoke/replace this registration. On cleanup failure,
        /// keep them alive and arrange recovery before destruction/uninitialization.
        /// `target` must be valid in this apartment; its COM callbacks must not
        /// unwind across FFI. Destroying the window remains the UI's responsibility.
        ///
        /// # Errors
        /// Propagates RegisterDragDrop errors, including an existing toolkit
        /// registration. Never revokes another component's registration on failure.
        pub unsafe fn register(window: HWND, target: IDropTarget) -> windows::core::Result<Self> {
            let api = WindowsOleApi { window, target };
            let registration = DropTargetRegistration::register(api, WindowId(window.0 as usize))?;
            Ok(Self { registration })
        }

        /// Detaches before the UI destroys its borrowed window.
        ///
        /// # Errors
        /// Returns the native revoke error and retains ownership for retry.
        pub fn detach(&mut self) -> windows::core::Result<()> {
            self.registration.detach()
        }
    }

    // Private construction confines native use to the unsafe registration contract.
    struct WindowsOleApi {
        window: HWND,
        target: IDropTarget,
    }

    impl DropTargetApi for WindowsOleApi {
        type Error = windows::core::Error;

        fn register(&mut self, _window: WindowId) -> Result<(), Self::Error> {
            // SAFETY: The constructor requires a live borrowed HWND and target on
            // this OLE-initialized STA. We retain the target; OLE AddRefs on success.
            unsafe { RegisterDragDrop(self.window, &self.target) }
        }

        fn revoke(&mut self, _window: WindowId) -> Result<(), Self::Error> {
            // SAFETY: Only a successful owned registration reaches this call,
            // on its original STA while the caller keeps the borrowed HWND alive.
            // RevokeDragDrop releases OLE's target reference, never the HWND.
            unsafe { RevokeDragDrop(self.window) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DropTargetApi, DropTargetRegistration, WindowId};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Register(WindowId),
        Revoke(WindowId),
        WindowDestroyed(WindowId),
    }

    #[derive(Clone, Default)]
    struct FakeApi {
        events: Arc<Mutex<Vec<Event>>>,
        fail_register: bool,
        fail_revoke: bool,
    }

    impl DropTargetApi for FakeApi {
        type Error = &'static str;

        fn register(&mut self, window: WindowId) -> Result<(), Self::Error> {
            self.events.lock().unwrap().push(Event::Register(window));
            if self.fail_register {
                Err("register failed")
            } else {
                Ok(())
            }
        }

        fn revoke(&mut self, window: WindowId) -> Result<(), Self::Error> {
            self.events.lock().unwrap().push(Event::Revoke(window));
            if std::mem::take(&mut self.fail_revoke) {
                Err("revoke failed")
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn registration_revokes_once_on_drop() {
        let api = FakeApi::default();
        let window = WindowId(7);
        let registration = DropTargetRegistration::register(api.clone(), window).unwrap();
        assert_eq!(*api.events.lock().unwrap(), [Event::Register(window)]);
        drop(registration);
        assert_eq!(
            *api.events.lock().unwrap(),
            [Event::Register(window), Event::Revoke(window)]
        );
    }

    #[test]
    fn explicit_detach_before_window_destruction_prevents_double_revoke() {
        let api = FakeApi::default();
        let window = WindowId(9);
        let mut registration = DropTargetRegistration::register(api.clone(), window).unwrap();
        registration.detach().unwrap();
        api.events
            .lock()
            .unwrap()
            .push(Event::WindowDestroyed(window));
        registration.detach().unwrap();
        drop(registration);
        assert_eq!(
            *api.events.lock().unwrap(),
            [
                Event::Register(window),
                Event::Revoke(window),
                Event::WindowDestroyed(window)
            ]
        );
    }

    #[test]
    fn failed_register_leaves_nothing_to_revoke() {
        let api = FakeApi {
            fail_register: true,
            ..FakeApi::default()
        };
        let window = WindowId(11);
        assert!(matches!(
            DropTargetRegistration::register(api.clone(), window),
            Err("register failed")
        ));
        assert_eq!(*api.events.lock().unwrap(), [Event::Register(window)]);
    }

    #[test]
    fn failed_detach_retains_registration_for_retry() {
        let api = FakeApi {
            fail_revoke: true,
            ..FakeApi::default()
        };
        let window = WindowId(13);
        let mut registration = DropTargetRegistration::register(api.clone(), window).unwrap();
        assert_eq!(registration.detach(), Err("revoke failed"));
        registration.detach().unwrap();
        drop(registration);
        assert_eq!(
            *api.events.lock().unwrap(),
            [
                Event::Register(window),
                Event::Revoke(window),
                Event::Revoke(window)
            ]
        );
    }

    #[test]
    fn registration_is_not_send_across_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<FakeApi>();

        // Inference is ambiguous if the registration ever implements Send.
        trait AmbiguousIfSend<A> {
            fn check() {}
        }
        impl<T: ?Sized> AmbiguousIfSend<()> for T {}
        impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
        let _ = <DropTargetRegistration<FakeApi> as AmbiguousIfSend<_>>::check;
    }
}
