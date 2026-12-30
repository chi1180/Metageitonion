//! エンジン層（GTK 非依存）: USI プロセス管理と出力パース。

pub mod option;
pub mod probe;
pub mod process;
pub mod protocol;
pub mod strength;
pub mod think;

pub use option::{UsiOption, UsiOptionKind};
pub use probe::{EngineProbe, probe_engine};
pub use process::{EngineError, EngineProcess};
pub use protocol::{EngineEvent, Score, SearchInfo, parse_line};
pub use strength::StrengthLevel;
pub use think::{ThinkConfig, ThinkMode};
