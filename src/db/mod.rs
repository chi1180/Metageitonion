//! 永続化層（GTK 非依存）: SQLite リポジトリとワーカースレッド。

pub mod engine_repo;
pub mod game_repo;
pub mod schema;
pub mod settings_repo;
pub mod worker;

pub use engine_repo::EngineProfile;
pub use game_repo::{GameDetail, GameStatus, GameSummary, MoveRecord, NewGame};
pub use schema::DbError;
pub use settings_repo::AppSettings;
pub use worker::DbHandle;
