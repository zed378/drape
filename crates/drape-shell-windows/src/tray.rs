//! Shell-owned tray registration. No desktop-icon visibility operations.

use std::{marker::PhantomData, rc::Rc};

const MAX_TOOLTIP_UNITS: usize = 127;
pub const ICON_ID: usize = 1;
pub const CALLBACK_MESSAGE: usize = 0x8031;
pub const COMMAND_MESSAGE: usize = 0x0111;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipError {
    TooLong,
    InteriorNul,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconSpec {
    tooltip: String,
}

impl TrayIconSpec {
    pub fn new(tooltip: impl Into<String>) -> Result<Self, TooltipError> {
        let tooltip = tooltip.into();
        if tooltip.contains('\0') {
            return Err(TooltipError::InteriorNul);
        }
        if tooltip.encode_utf16().count() > MAX_TOOLTIP_UNITS {
            return Err(TooltipError::TooLong);
        }
        Ok(Self { tooltip })
    }

    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    ContextMenu,
    Activate,
    Command(u16),
    TaskbarRecreated,
    Ignored,
}

impl TrayEvent {
    /// Decodes bounded Win32 callback values without narrowing oversized inputs.
    pub fn decode(message: usize, wparam: usize, lparam: isize, taskbar_message: u32) -> Self {
        if message == taskbar_message as usize && wparam == 0 && lparam == 0 {
            return Self::TaskbarRecreated;
        }
        if message == COMMAND_MESSAGE {
            if lparam == 0 && (1..=4).contains(&wparam) {
                return Self::Command(wparam as u16);
            }
            return Self::Ignored;
        }
        if message == CALLBACK_MESSAGE
            && wparam == ICON_ID
            && (0..=u16::MAX as isize).contains(&lparam)
        {
            return match lparam as u16 {
                0x007b | 0x0205 => Self::ContextMenu,
                0x0202 | 0x0203 => Self::Activate,
                _ => Self::Ignored,
            };
        }
        Self::Ignored
    }
}

/// Minimal shell API seam. The caller owns the API object and its native thread.
pub trait TrayApi {
    type Error;

    fn register_window_message(&mut self) -> Result<u32, Self::Error>;
    fn add(&mut self, spec: &TrayIconSpec) -> Result<(), Self::Error>;
    fn modify(&mut self, spec: &TrayIconSpec) -> Result<(), Self::Error>;
    fn delete(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayState {
    generation: u64,
    registered: bool,
    active: bool,
    taskbar_readded: bool,
}

impl TrayState {
    pub fn new(generation: u64, registered: bool) -> Self {
        Self {
            generation,
            registered,
            active: true,
            taskbar_readded: false,
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn is_registered(&self) -> bool {
        self.registered
    }
}

/// Owns exactly one Shell_NotifyIcon registration and releases it on drop.
/// This type is intentionally bound to its creating thread.
#[must_use = "Keep the tray registration alive for the desired icon lifetime"]
pub struct TrayRegistration<A: TrayApi> {
    api: A,
    spec: TrayIconSpec,
    state: TrayState,
    taskbar_message: u32,
    _owning_thread: PhantomData<Rc<()>>,
}

impl<A: TrayApi> TrayRegistration<A> {
    pub fn create(mut api: A, spec: TrayIconSpec, generation: u64) -> Result<Self, A::Error> {
        let taskbar_message = api.register_window_message()?;
        api.add(&spec)?;
        Ok(Self {
            api,
            spec,
            state: TrayState::new(generation, true),
            taskbar_message,
            _owning_thread: PhantomData,
        })
    }

    pub fn generation(&self) -> u64 {
        self.state.generation
    }
    pub fn taskbar_message(&self) -> u32 {
        self.taskbar_message
    }
    pub fn state(&self) -> TrayState {
        self.state
    }

    pub fn modify(&mut self, spec: TrayIconSpec) -> Result<bool, A::Error> {
        if !self.state.active || !self.state.registered {
            return Ok(false);
        }
        self.api.modify(&spec)?;
        self.spec = spec;
        Ok(true)
    }

    pub fn replace_generation(&mut self, generation: u64) -> bool {
        if !self.state.active || generation <= self.state.generation {
            return false;
        }
        self.state.generation = generation;
        self.state.taskbar_readded = false;
        true
    }

    /// Returns only current-generation active events; taskbar recovery adds once per generation.
    pub fn handle(&mut self, generation: u64, event: TrayEvent) -> Result<TrayEvent, A::Error> {
        if !self.state.active || generation != self.state.generation || event == TrayEvent::Ignored
        {
            return Ok(TrayEvent::Ignored);
        }
        if event == TrayEvent::TaskbarRecreated {
            if self.state.taskbar_readded {
                return Ok(TrayEvent::Ignored);
            }
            self.api.add(&self.spec)?;
            self.state.registered = true;
            self.state.taskbar_readded = true;
        }
        Ok(event)
    }

    /// Closes event admission before attempting native unregister.
    pub fn shutdown(&mut self) -> Result<(), A::Error> {
        self.state.active = false;
        if self.state.registered {
            self.api.delete()?;
            self.state.registered = false;
        }
        Ok(())
    }
}

impl<A: TrayApi> Drop for TrayRegistration<A> {
    fn drop(&mut self) {
        if self.state.registered {
            let _ = self.api.delete();
            self.state.registered = false;
        }
    }
}

#[cfg(windows)]
pub use native::WindowsTray;

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::{ICON_ID, TrayApi, TrayEvent, TrayIconSpec, TrayRegistration};
    use std::{
        ffi::c_void,
        marker::PhantomData,
        mem::size_of,
        panic::{AssertUnwindSafe, catch_unwind},
        rc::Rc,
        sync::mpsc::{Receiver, SyncSender, sync_channel},
    };
    use windows::{
        Win32::{
            Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
            System::LibraryLoader::GetModuleHandleW,
            UI::{
                Shell::{
                    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                    NOTIFYICONDATAW, Shell_NotifyIconW,
                },
                WindowsAndMessaging::{
                    CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
                    GetWindowLongPtrW, HWND_MESSAGE, IDI_APPLICATION, LoadIconW, RegisterClassExW,
                    RegisterWindowMessageW, SetWindowLongPtrW, UnregisterClassW, WM_NCCREATE,
                    WM_NCDESTROY, WNDCLASSEXW, WS_POPUP,
                },
            },
        },
        core::{Error, PCWSTR, w},
    };

    const CALLBACK_CAPACITY: usize = 64;
    const WINDOW_CLASS: PCWSTR = w!("Drape.Tray.Callback.v1");
    const WM_APP_CALLBACK: u32 = 0x8000 + 0x31;

    struct WindowData {
        sender: SyncSender<TrayEvent>,
        taskbar_message: u32,
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        catch_unwind(AssertUnwindSafe(|| unsafe {
            window_proc_inner(hwnd, message, wparam, lparam)
        }))
        .unwrap_or_default()
    }

    unsafe fn window_proc_inner(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_NCCREATE {
            // SAFETY: Windows sends WM_NCCREATE synchronously with a valid CREATESTRUCTW;
            // lpCreateParams points to the Box retained by WindowOwner through destruction.
            let create = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            // SAFETY: hwnd is the window being created and the pointer remains owned by WindowOwner.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize) };
            return LRESULT(1);
        }
        // SAFETY: hwnd is the callback's live window; user data is set during WM_NCCREATE.
        let data_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowData;
        if data_ptr.is_null() {
            // SAFETY: forwards an unhandled message for the live callback window.
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        if message == WM_NCDESTROY {
            // SAFETY: clears the pointer before its WindowOwner drops the Box.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
        } else {
            // SAFETY: WindowOwner keeps the Box alive until WM_NCDESTROY completes.
            let data = unsafe { &*data_ptr };
            let event =
                TrayEvent::decode(message as usize, wparam.0, lparam.0, data.taskbar_message);
            if event != TrayEvent::Ignored {
                let _ = data.sender.try_send(event);
            }
        }
        // SAFETY: preserves default processing for all messages not consumed here.
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    struct WindowClass {
        instance: HINSTANCE,
    }
    impl WindowClass {
        fn register(instance: HINSTANCE) -> windows::core::Result<Self> {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: WINDOW_CLASS,
                ..Default::default()
            };
            // SAFETY: class is fully initialized and WINDOW_CLASS has static lifetime.
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(Error::from_win32());
            }
            Ok(Self { instance })
        }
    }
    impl Drop for WindowClass {
        fn drop(&mut self) {
            // SAFETY: this owner registered the class and WindowOwner fields are dropped first.
            let _ = unsafe { UnregisterClassW(WINDOW_CLASS, Some(self.instance)) };
        }
    }

    struct WindowOwner {
        hwnd: HWND,
        data: Box<WindowData>,
    }
    impl WindowOwner {
        fn create(
            instance: HINSTANCE,
            parent: Option<HWND>,
            data: Box<WindowData>,
        ) -> windows::core::Result<Self> {
            let param = (&*data as *const WindowData).cast::<c_void>();
            // SAFETY: class is registered; the boxed create data outlives this call and
            // remains in WindowOwner until destruction; parent is either HWND_MESSAGE or None.
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    WINDOW_CLASS,
                    w!("Drape tray callback"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    parent,
                    None,
                    Some(instance),
                    Some(param),
                )?
            };
            Ok(Self { hwnd, data })
        }
    }
    impl Drop for WindowOwner {
        fn drop(&mut self) {
            // SAFETY: hwnd is uniquely owned, created by this owner and destroyed once.
            let _ = unsafe { DestroyWindow(self.hwnd) };
            let _ = &self.data;
        }
    }

    struct TrayWindows {
        message_only: WindowOwner,
        _broadcast_receiver: WindowOwner,
        _class: WindowClass,
    }

    struct WindowsTrayApi {
        hwnd: HWND,
        taskbar_message: u32,
    }
    impl TrayApi for WindowsTrayApi {
        type Error = Error;
        fn register_window_message(&mut self) -> windows::core::Result<u32> {
            Ok(self.taskbar_message)
        }
        fn add(&mut self, spec: &TrayIconSpec) -> windows::core::Result<()> {
            self.notify(NIM_ADD, spec)
        }
        fn modify(&mut self, spec: &TrayIconSpec) -> windows::core::Result<()> {
            self.notify(NIM_MODIFY, spec)
        }
        fn delete(&mut self) -> windows::core::Result<()> {
            let data = self.notify_data(TrayIconSpec::new("").expect("empty tooltip is valid"));
            // SAFETY: data is fully initialized for this owned notification window and remains live.
            if unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }.as_bool() {
                Ok(())
            } else {
                Err(Error::from_win32())
            }
        }
    }
    impl WindowsTrayApi {
        fn notify(
            &self,
            action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE,
            spec: &TrayIconSpec,
        ) -> windows::core::Result<()> {
            let data = self.notify_data(spec.clone());
            // SAFETY: data's handles are live for this synchronous call; hwnd belongs to TrayWindows.
            if unsafe { Shell_NotifyIconW(action, &data) }.as_bool() {
                Ok(())
            } else {
                Err(Error::from_win32())
            }
        }
        fn notify_data(&self, spec: TrayIconSpec) -> NOTIFYICONDATAW {
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: ICON_ID as u32,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_APP_CALLBACK,
                ..Default::default()
            };
            // SAFETY: Windows provides the shared stock application icon; it is borrowed and never destroyed.
            data.hIcon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
            for (slot, unit) in data
                .szTip
                .iter_mut()
                .zip(spec.tooltip().encode_utf16().chain(std::iter::once(0)))
            {
                *slot = unit;
            }
            data
        }
    }

    /// Owns a message-only callback window and a hidden top-level receiver for the shell broadcast.
    /// TaskbarCreated is broadcast only to top-level windows, so the second receiver is required.
    #[must_use]
    pub struct WindowsTray {
        registration: TrayRegistration<WindowsTrayApi>,
        receiver: Receiver<TrayEvent>,
        _windows: TrayWindows,
        _thread_bound: PhantomData<Rc<()>>,
    }
    impl WindowsTray {
        pub fn create(spec: TrayIconSpec, generation: u64) -> windows::core::Result<Self> {
            // SAFETY: RegisterWindowMessageW reads this static, NUL-terminated name synchronously.
            let taskbar_message = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
            if taskbar_message == 0 {
                return Err(Error::from_win32());
            }
            // SAFETY: retrieves the current process module handle for class/window creation.
            let module = unsafe { GetModuleHandleW(PCWSTR::null())? };
            let instance = HINSTANCE(module.0);
            let class = WindowClass::register(instance)?;
            let (sender, receiver) = sync_channel(CALLBACK_CAPACITY);
            let make_data = || {
                Box::new(WindowData {
                    sender: sender.clone(),
                    taskbar_message,
                })
            };
            let message_only = WindowOwner::create(instance, Some(HWND_MESSAGE), make_data())?;
            let broadcast_receiver = WindowOwner::create(instance, None, make_data())?;
            let windows = TrayWindows {
                message_only,
                _broadcast_receiver: broadcast_receiver,
                _class: class,
            };
            let api = WindowsTrayApi {
                hwnd: windows.message_only.hwnd,
                taskbar_message,
            };
            let registration = TrayRegistration::create(api, spec, generation)?;
            Ok(Self {
                registration,
                receiver,
                _windows: windows,
                _thread_bound: PhantomData,
            })
        }

        pub fn try_recv(&self) -> Option<TrayEvent> {
            self.receiver.try_recv().ok()
        }
        pub fn state(&self) -> super::TrayState {
            self.registration.state()
        }
        pub fn handle(
            &mut self,
            generation: u64,
            event: TrayEvent,
        ) -> windows::core::Result<TrayEvent> {
            self.registration.handle(generation, event)
        }
        pub fn shutdown(&mut self) -> windows::core::Result<()> {
            self.registration.shutdown()
        }
        pub fn replace_generation(&mut self, generation: u64) -> bool {
            self.registration.replace_generation(generation)
        }
        pub fn taskbar_message(&self) -> u32 {
            self.registration.taskbar_message()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Clone, Default)]
    struct FakeApi {
        calls: Rc<RefCell<Vec<&'static str>>>,
        fail_modify: bool,
        fail_add: bool,
    }
    impl TrayApi for FakeApi {
        type Error = &'static str;
        fn register_window_message(&mut self) -> Result<u32, Self::Error> {
            Ok(0xc123)
        }
        fn add(&mut self, _: &TrayIconSpec) -> Result<(), Self::Error> {
            self.calls.borrow_mut().push("add");
            if self.fail_add {
                Err("add failed")
            } else {
                Ok(())
            }
        }
        fn modify(&mut self, _: &TrayIconSpec) -> Result<(), Self::Error> {
            self.calls.borrow_mut().push("modify");
            if self.fail_modify {
                Err("modify failed")
            } else {
                Ok(())
            }
        }
        fn delete(&mut self) -> Result<(), Self::Error> {
            self.calls.borrow_mut().push("delete");
            Ok(())
        }
    }
    fn spec() -> TrayIconSpec {
        TrayIconSpec::new("Drape").unwrap()
    }

    #[test]
    fn tooltip_longer_than_shell_limit_is_rejected() {
        assert!(TrayIconSpec::new("a".repeat(127)).is_ok());
        assert_eq!(
            TrayIconSpec::new("a".repeat(128)),
            Err(TooltipError::TooLong)
        );
        assert!(TrayIconSpec::new("\u{1f600}".repeat(63)).is_ok());
        assert_eq!(
            TrayIconSpec::new("\u{1f600}".repeat(64)),
            Err(TooltipError::TooLong)
        );
        assert_eq!(TrayIconSpec::new("a\0b"), Err(TooltipError::InteriorNul));
    }
    #[test]
    fn tray_callback_decoder_ignores_unknown_and_oversized_values() {
        let decode = |m, w, l| TrayEvent::decode(m, w, l, 0xc123);
        assert_eq!(
            decode(CALLBACK_MESSAGE, ICON_ID, 0x205),
            TrayEvent::ContextMenu
        );
        assert_eq!(
            decode(CALLBACK_MESSAGE, ICON_ID, 0x202),
            TrayEvent::Activate
        );
        assert_eq!(decode(0xc123, 0, 0), TrayEvent::TaskbarRecreated);
        for id in 1..=4 {
            assert_eq!(
                decode(COMMAND_MESSAGE, id, 0),
                TrayEvent::Command(id as u16)
            );
        }
        for (m, w, l) in [
            (0, 0, 0),
            (0xc124, 0, 0),
            (COMMAND_MESSAGE, 5, 0),
            (COMMAND_MESSAGE, usize::MAX, 0),
            (COMMAND_MESSAGE, 0x10001, 0),
            (COMMAND_MESSAGE, 1, 1),
            (CALLBACK_MESSAGE, ICON_ID, isize::MAX),
            (CALLBACK_MESSAGE, ICON_ID, -1),
            (CALLBACK_MESSAGE, usize::MAX, 0x205),
            (CALLBACK_MESSAGE, ICON_ID, 0x999),
            (0xc123, 1, 0),
        ] {
            assert_eq!(decode(m, w, l), TrayEvent::Ignored);
        }
    }
    #[test]
    fn registration_deletes_icon_exactly_once_on_drop() {
        let api = FakeApi {
            fail_modify: true,
            ..FakeApi::default()
        };
        let calls = api.calls.clone();
        let mut owner = TrayRegistration::create(api, spec(), 7).unwrap();
        assert_eq!(owner.modify(spec()), Err("modify failed"));
        drop(owner);
        assert_eq!(*calls.borrow(), ["add", "modify", "delete"]);
    }
    #[test]
    fn taskbar_recreated_re_adds_icon_once_for_current_generation() {
        let api = FakeApi::default();
        let calls = api.calls.clone();
        let mut owner = TrayRegistration::create(api, spec(), 7).unwrap();
        assert_eq!(
            owner.handle(6, TrayEvent::TaskbarRecreated).unwrap(),
            TrayEvent::Ignored
        );
        assert_eq!(
            owner.handle(7, TrayEvent::TaskbarRecreated).unwrap(),
            TrayEvent::TaskbarRecreated
        );
        assert_eq!(
            owner.handle(7, TrayEvent::TaskbarRecreated).unwrap(),
            TrayEvent::Ignored
        );
        assert_eq!(*calls.borrow(), ["add", "add"]);
        assert!(owner.replace_generation(8));
        assert!(!owner.replace_generation(7));
        assert_eq!(
            owner.handle(7, TrayEvent::Command(2)).unwrap(),
            TrayEvent::Ignored
        );
        owner.handle(8, TrayEvent::TaskbarRecreated).unwrap();
        assert_eq!(*calls.borrow(), ["add", "add", "add"]);
    }
    #[test]
    fn events_after_shutdown_are_ignored() {
        let api = FakeApi::default();
        let calls = api.calls.clone();
        let mut owner = TrayRegistration::create(api, spec(), 7).unwrap();
        owner.shutdown().unwrap();
        owner.shutdown().unwrap();
        for event in [
            TrayEvent::TaskbarRecreated,
            TrayEvent::Command(2),
            TrayEvent::Activate,
        ] {
            assert_eq!(owner.handle(7, event).unwrap(), TrayEvent::Ignored);
        }
        assert!(!owner.replace_generation(8));
        assert_eq!(owner.modify(spec()), Ok(false));
        drop(owner);
        assert_eq!(*calls.borrow(), ["add", "delete"]);
    }
    #[test]
    fn failed_add_never_claims_a_registration() {
        let api = FakeApi {
            fail_add: true,
            ..FakeApi::default()
        };
        let calls = api.calls.clone();
        assert!(TrayRegistration::create(api, spec(), 7).is_err());
        assert_eq!(*calls.borrow(), ["add"]);
    }
}
