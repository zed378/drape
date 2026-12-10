//! Startup configuration loading at the application boundary.
#![cfg_attr(not(test), allow(dead_code))]
// R1-05 save/flush wiring will consume the retained application service.

use drape_core::app_service::DrapeService;
use drape_core::config_store::{ConfigLoad, ConfigStore, ConfigStoreError};
use drape_core::ports::{Cancellation, OperationId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadOutcome {
    SafeDefault,
    Loaded,
    ReadOnly,
    Degraded,
}

pub(crate) fn load_service<S: ConfigStore>(
    mut store: S,
    operation: OperationId,
) -> (DrapeService, LoadOutcome) {
    let loaded = store.load(operation, &Cancellation::default());
    let outcome = match &loaded {
        Ok(ConfigLoad::Empty { .. }) => LoadOutcome::SafeDefault,
        Ok(ConfigLoad::Loaded { .. }) => LoadOutcome::Loaded,
        Ok(ConfigLoad::ReadOnly { .. }) => LoadOutcome::ReadOnly,
        Err(_) => LoadOutcome::Degraded,
    };
    (DrapeService::from_loaded(loaded), outcome)
}

pub(crate) fn degraded_service() -> DrapeService {
    DrapeService::from_loaded(Err(ConfigStoreError::NotLoaded))
}

#[cfg(windows)]
struct WindowsGuidSource;

#[cfg(windows)]
impl drape_infrastructure::config::GuidSource for WindowsGuidSource {
    fn next_guid(&mut self) -> Result<drape_core::domain::Guid, drape_core::ports::PortError> {
        drape_shell_windows::guid::new_guid().ok_or(drape_core::ports::PortError::Unavailable)
    }
}

#[cfg(windows)]
pub(crate) fn open_store() -> Result<impl ConfigStore, LoadOutcome> {
    use drape_core::domain::Page;
    use drape_infrastructure::config::{GuidSource, JsonConfigStore};
    use drape_shell_windows::{config_store::WindowsFileSystem, path_keys::WindowsPathKeys};

    let root =
        drape_shell_windows::log_directory::config_root().map_err(|_| LoadOutcome::Degraded)?;
    match std::fs::create_dir(&root) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(LoadOutcome::Degraded),
    }
    let files = WindowsFileSystem::open(&root).map_err(|_| LoadOutcome::Degraded)?;
    let mut ids = WindowsGuidSource;
    let page_id = ids.next_guid().map_err(|_| LoadOutcome::Degraded)?;
    let fallback_page = Page::new(page_id, "Main".into(), 0).map_err(|_| LoadOutcome::Degraded)?;
    Ok(JsonConfigStore::new(
        files,
        WindowsPathKeys,
        ids,
        fallback_page,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use drape_core::config_store::{ConfigLoad, ConfigSave, ConfigStoreError};
    use drape_core::domain::DomainConfig;
    use drape_core::ports::{Cancellation, FileSystemError};

    struct FakeStore(Result<ConfigLoad, ConfigStoreError>);

    impl ConfigStore for FakeStore {
        fn load(
            &mut self,
            operation: OperationId,
            cancellation: &Cancellation,
        ) -> Result<ConfigLoad, ConfigStoreError> {
            assert_eq!(operation, OperationId(7));
            assert!(!cancellation.is_cancelled());
            self.0.clone()
        }

        fn save(&mut self, _: OperationId, _: &DomainConfig, _: &Cancellation) -> ConfigSave {
            panic!("startup must not save configuration")
        }
    }

    #[test]
    fn missing_config_loads_safe_default() {
        let (service, outcome) = load_service(
            FakeStore(Ok(ConfigLoad::Empty { quarantined: false })),
            OperationId(7),
        );
        assert_eq!(outcome, LoadOutcome::SafeDefault);
        assert!(!service.is_degraded());
        assert_eq!(service.config().pages().len(), 1);
        assert!(service.config().drapes().is_empty());
    }

    #[test]
    fn corrupt_config_is_degraded_not_fatal() {
        let (mut service, outcome) = load_service(
            FakeStore(Err(ConfigStoreError::QuarantineFailed(
                FileSystemError::Unavailable,
            ))),
            OperationId(7),
        );
        assert_eq!(outcome, LoadOutcome::Degraded);
        assert!(service.is_degraded());
        assert!(service.config().drapes().is_empty());
        assert!(
            service
                .poll_save(drape_core::TimestampMillis(1_000))
                .is_none()
        );
    }
}
