use serde::{Deserialize, Serialize};

/// エンジンの思考設定。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThinkMode {
    Movetime,
    Depth,
    Nodes,
}

impl ThinkMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Movetime => "movetime",
            Self::Depth => "depth",
            Self::Nodes => "nodes",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "movetime" => Some(Self::Movetime),
            "depth" => Some(Self::Depth),
            "nodes" => Some(Self::Nodes),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ThinkConfig {
    pub mode: ThinkMode,
    pub value: u32,
}

impl Default for ThinkConfig {
    fn default() -> Self {
        Self {
            mode: ThinkMode::Movetime,
            value: 3000,
        }
    }
}

impl ThinkConfig {
    pub fn go_command(&self) -> String {
        format!("go {} {}", self.mode.as_str(), self.value)
    }
}
