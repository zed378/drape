//! Pure application state transitions and debounced persistence coordination.
#![cfg_attr(not(test), allow(dead_code))]
// R1-05 application service is wired by the composition root in a later task.

use crate::TimestampMillis;
use crate::config_store::{ConfigLoad, ConfigStoreError};
use crate::domain::{Bounds, DomainConfig, DomainError, Drape, DrapeItem, Guid};
use crate::save_debounce::{SaveDebouncer, SaveFailure, SaveRequest};
use std::fmt;

pub const MAX_DRAPES: usize = 20;
pub const MAX_ITEMS_PER_DRAPE: usize = 200;
pub const MAX_TITLE_CHARS: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    CreateDrape { title: String, rect: Bounds },
    RenameDrape { drape: Guid, title: String },
    MoveResizeDrape { drape: Guid, bounds: Bounds },
    DeleteDrape { drape: Guid },
    AssignItem { item: DrapeItem, drape: Guid },
    UnassignItem { item: Guid },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CommandOutcome {
    Changed,
    Deleted { items: Vec<DrapeItem> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    Degraded,
    ReadOnly,
    NotFound,
    InvalidTitle,
    LimitExceeded,
    Duplicate,
    Domain(DomainError),
}
impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Degraded => "service is in degraded mode",
            Self::ReadOnly => "configuration is read-only",
            Self::NotFound => "entity not found",
            Self::InvalidTitle => "invalid title",
            Self::LimitExceeded => "resource limit exceeded",
            Self::Duplicate => "duplicate membership",
            Self::Domain(_) => "invalid domain value",
        })
    }
}
impl std::error::Error for ServiceError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SaveBatch {
    pub request: SaveRequest,
    pub config: DomainConfig,
}

#[derive(Debug)]
pub struct DrapeService {
    config: DomainConfig,
    debouncer: SaveDebouncer,
    degraded: bool,
    next_id: u8,
}

impl DrapeService {
    pub fn from_loaded(load: Result<ConfigLoad, ConfigStoreError>) -> Self {
        match load {
            Ok(ConfigLoad::Loaded { config, .. })
            | Ok(ConfigLoad::ReadOnly {
                config: Some(config),
                ..
            }) => Self {
                next_id: next_id(&config),
                config,
                debouncer: SaveDebouncer::default(),
                degraded: false,
            },
            Ok(ConfigLoad::Empty { .. }) | Ok(ConfigLoad::ReadOnly { config: None, .. }) => Self {
                config: safe_default(),
                debouncer: SaveDebouncer::default(),
                degraded: false,
                next_id: 2,
            },
            Err(_) => Self {
                config: safe_default(),
                debouncer: SaveDebouncer::default(),
                degraded: true,
                next_id: 2,
            },
        }
    }
    pub fn config(&self) -> &DomainConfig {
        &self.config
    }
    pub fn is_degraded(&self) -> bool {
        self.degraded
    }
    pub fn execute(
        &mut self,
        command: Command,
        now: TimestampMillis,
    ) -> Result<CommandOutcome, ServiceError> {
        if self.degraded {
            return Err(ServiceError::Degraded);
        }
        if self.config.is_read_only() {
            return Err(ServiceError::ReadOnly);
        }
        let (updated, outcome) = self.apply(command)?;
        self.config = updated;
        self.debouncer.mark_dirty(now);
        Ok(outcome)
    }
    pub fn poll_save(&mut self, now: TimestampMillis) -> Option<SaveBatch> {
        if self.degraded {
            None
        } else {
            self.debouncer.poll(now).map(|request| SaveBatch {
                request,
                config: self.config.clone(),
            })
        }
    }
    pub fn save_started(&mut self, request: SaveRequest) -> bool {
        self.debouncer.save_started(request.revision)
    }
    pub fn save_finished(&mut self, request: SaveRequest, result: Result<(), SaveFailure>) -> bool {
        self.debouncer.save_finished(request.revision, result)
    }

    fn apply(&mut self, command: Command) -> Result<(DomainConfig, CommandOutcome), ServiceError> {
        match command {
            Command::CreateDrape { title, rect } => {
                validate_title(&title)?;
                if self.config.drapes().len() >= MAX_DRAPES {
                    return Err(ServiceError::LimitExceeded);
                }
                let page = self
                    .config
                    .pages()
                    .first()
                    .ok_or(ServiceError::NotFound)?
                    .id();
                let drape = Drape::new(self.fresh_id(), page, title, rect, Vec::new())
                    .map_err(ServiceError::Domain)?;
                self.config
                    .add_drape(drape)
                    .map(|c| (c, CommandOutcome::Changed))
                    .map_err(ServiceError::Domain)
            }
            Command::RenameDrape { drape, title } => {
                validate_title(&title)?;
                let current = self.find_drape(drape)?.clone();
                self.config
                    .replace_drape(current.rename(title).map_err(ServiceError::Domain)?)
                    .map(|c| (c, CommandOutcome::Changed))
                    .map_err(ServiceError::Domain)
            }
            Command::MoveResizeDrape { drape, bounds } => {
                let current = self.find_drape(drape)?.clone();
                self.config
                    .replace_drape(current.with_bounds(bounds))
                    .map(|c| (c, CommandOutcome::Changed))
                    .map_err(ServiceError::Domain)
            }
            Command::DeleteDrape { drape } => {
                let current = self.find_drape(drape)?.clone();
                let items = current.items().to_vec();
                self.config
                    .remove_drape(drape)
                    .map(|c| (c, CommandOutcome::Deleted { items }))
                    .map_err(ServiceError::Domain)
            }
            Command::AssignItem { item, drape } => {
                let target = self.find_drape(drape)?.clone();
                if target.items().len() >= MAX_ITEMS_PER_DRAPE {
                    return Err(ServiceError::LimitExceeded);
                }
                let mut updated = self.config.clone();
                for existing in self.config.drapes() {
                    if existing.items().iter().any(|candidate| {
                        candidate.id() == item.id() || candidate.path_key() == item.path_key()
                    }) {
                        updated = updated
                            .replace_drape(existing.remove_item(item.id()))
                            .map_err(ServiceError::Domain)?;
                    }
                }
                let target = updated
                    .drapes()
                    .iter()
                    .find(|candidate| candidate.id() == drape)
                    .ok_or(ServiceError::NotFound)?
                    .clone();
                let target = target.add_item(item).map_err(|e| {
                    if matches!(e, DomainError::Duplicate(_)) {
                        ServiceError::Duplicate
                    } else {
                        ServiceError::Domain(e)
                    }
                })?;
                updated
                    .replace_drape(target)
                    .map(|c| (c, CommandOutcome::Changed))
                    .map_err(ServiceError::Domain)
            }
            Command::UnassignItem { item } => {
                let owner = self
                    .config
                    .drapes()
                    .iter()
                    .find(|d| d.items().iter().any(|candidate| candidate.id() == item))
                    .ok_or(ServiceError::NotFound)?
                    .id();
                let drape = self.find_drape(owner)?.remove_item(item);
                self.config
                    .replace_drape(drape)
                    .map(|c| (c, CommandOutcome::Changed))
                    .map_err(ServiceError::Domain)
            }
        }
    }
    fn find_drape(&self, id: Guid) -> Result<&Drape, ServiceError> {
        self.config
            .drapes()
            .iter()
            .find(|drape| drape.id() == id)
            .ok_or(ServiceError::NotFound)
    }
    fn fresh_id(&mut self) -> Guid {
        loop {
            let candidate = Guid::from_bytes([self.next_id; 16])
                .unwrap_or_else(|_| Guid::from_bytes([1; 16]).unwrap());
            self.next_id = self.next_id.saturating_add(1);
            if self
                .config
                .drapes()
                .iter()
                .all(|drape| drape.id() != candidate)
            {
                return candidate;
            }
        }
    }
}

fn validate_title(title: &str) -> Result<(), ServiceError> {
    if title.trim().is_empty()
        || title.chars().count() > MAX_TITLE_CHARS
        || title.chars().any(char::is_control)
    {
        Err(ServiceError::InvalidTitle)
    } else {
        Ok(())
    }
}
fn safe_default() -> DomainConfig {
    DomainConfig::new(
        1,
        vec![
            crate::domain::Page::new(Guid::from_bytes([1; 16]).unwrap(), "Main".into(), 0).unwrap(),
        ],
        Vec::new(),
    )
    .unwrap()
}
fn next_id(config: &DomainConfig) -> u8 {
    config
        .drapes()
        .iter()
        .filter_map(|drape| drape.id().as_bytes().first().copied())
        .max()
        .unwrap_or(1)
        .saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_store::{ConfigLoad, ConfigOrigin};
    use crate::domain::{DrapeItem, ItemKind, Page, PathKey};
    use std::ffi::OsString;
    fn id(n: u8) -> Guid {
        Guid::from_bytes([n; 16]).unwrap()
    }
    fn bounds() -> Bounds {
        Bounds::new(
            "monitor".into(),
            [0.0, 0.0, 320.0, 240.0],
            96.0,
            [0.0, 0.0, 1.0, 1.0],
        )
        .unwrap()
    }
    fn page() -> Page {
        Page::new(id(1), "Main".into(), 0).unwrap()
    }
    fn item(n: u8) -> DrapeItem {
        DrapeItem::new(
            id(n),
            ItemKind::File,
            OsString::from(format!("item-{n}")),
            PathKey::new(format!("key-{n}")).unwrap(),
            TimestampMillis(0),
        )
        .unwrap()
    }
    fn config_with_drape(items: Vec<DrapeItem>) -> DomainConfig {
        DomainConfig::new(
            1,
            vec![page()],
            vec![Drape::new(id(2), id(1), "Work".into(), bounds(), items).unwrap()],
        )
        .unwrap()
    }
    fn loaded(config: DomainConfig) -> DrapeService {
        DrapeService::from_loaded(Ok(ConfigLoad::Loaded {
            config,
            origin: ConfigOrigin::Current,
            quarantined: false,
            repairs: vec![],
        }))
    }
    #[test]
    fn missing_config_starts_with_safe_default() {
        let service = DrapeService::from_loaded(Ok(ConfigLoad::Empty { quarantined: false }));
        assert!(!service.is_degraded());
        assert!(service.config().drapes().is_empty());
    }
    #[test]
    fn invalid_config_enters_degraded_mode_without_saving() {
        let mut service = DrapeService::from_loaded(Err(ConfigStoreError::NotLoaded));
        assert!(service.is_degraded());
        assert!(service.poll_save(TimestampMillis(1_000)).is_none());
    }
    #[test]
    fn assigning_an_item_moves_it_out_of_its_previous_drape() {
        let first = item(3);
        let second = Drape::new(id(4), id(1), "Other".into(), bounds(), vec![]).unwrap();
        let config = DomainConfig::new(
            1,
            vec![page()],
            vec![
                Drape::new(id(2), id(1), "Work".into(), bounds(), vec![first.clone()]).unwrap(),
                second,
            ],
        )
        .unwrap();
        let mut service = loaded(config);
        service
            .execute(
                Command::AssignItem {
                    item: first,
                    drape: id(4),
                },
                TimestampMillis(1),
            )
            .unwrap();
        assert!(service.config().drapes()[0].items().is_empty());
        assert_eq!(service.config().drapes()[1].items().len(), 1);
    }
    #[test]
    fn delete_drape_returns_items_as_references_only() {
        let mut service = loaded(config_with_drape(vec![item(3)]));
        let outcome = service
            .execute(Command::DeleteDrape { drape: id(2) }, TimestampMillis(1))
            .unwrap();
        assert_eq!(
            outcome,
            CommandOutcome::Deleted {
                items: vec![item(3)]
            }
        );
        assert!(service.config().drapes().is_empty());
    }
    #[test]
    fn invalid_command_changes_nothing_and_does_not_mark_dirty() {
        let mut service = loaded(config_with_drape(vec![]));
        let before = service.config().clone();
        assert_eq!(
            service.execute(
                Command::RenameDrape {
                    drape: id(99),
                    title: "Nope".into()
                },
                TimestampMillis(1)
            ),
            Err(ServiceError::NotFound)
        );
        assert_eq!(*service.config(), before);
        assert!(service.poll_save(TimestampMillis(1_000)).is_none());
    }
    #[test]
    fn successful_commands_schedule_one_debounced_save() {
        let mut service = loaded(config_with_drape(vec![]));
        service
            .execute(
                Command::RenameDrape {
                    drape: id(2),
                    title: "Renamed".into(),
                },
                TimestampMillis(0),
            )
            .unwrap();
        service
            .execute(
                Command::MoveResizeDrape {
                    drape: id(2),
                    bounds: bounds(),
                },
                TimestampMillis(100),
            )
            .unwrap();
        assert!(service.poll_save(TimestampMillis(599)).is_none());
        let request = service.poll_save(TimestampMillis(600)).unwrap();
        assert_eq!(request.request.revision, 2);
        assert!(service.poll_save(TimestampMillis(601)).is_none());
    }
}
