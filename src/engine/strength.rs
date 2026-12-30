//! 強さプリセット: 級・段レベルに応じて USI オプション
//! `SkillLevel` / `DepthLimit` / `NodesLimit` を書き換える。

use std::collections::BTreeMap;

use super::option::{UsiOption, UsiOptionKind};

pub const SKILL_LEVEL_OPTION: &str = "SkillLevel";
pub const DEPTH_LIMIT_OPTION: &str = "DepthLimit";
pub const NODES_LIMIT_OPTION: &str = "NodesLimit";

/// 級・段レベルの目安。各プリセットは表の範囲から代表値を 1 つずつ使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrengthLevel {
    /// 初心者〜10級前後
    BeginnerTo10Kyu,
    /// 5〜9級
    Kyu5To9,
    /// 1〜4級
    Kyu1To4,
    /// 初段〜三段
    Dan1To3,
    /// 四段〜六段
    Dan4To6,
    /// 七段〜高段者
    Dan7Plus,
    /// 全力（検討用）
    FullPower,
}

impl StrengthLevel {
    pub const ALL: [Self; 7] = [
        Self::BeginnerTo10Kyu,
        Self::Kyu5To9,
        Self::Kyu1To4,
        Self::Dan1To3,
        Self::Dan4To6,
        Self::Dan7Plus,
        Self::FullPower,
    ];

    pub fn skill_level(self) -> i64 {
        match self {
            Self::BeginnerTo10Kyu | Self::Kyu5To9 => 0,
            Self::Kyu1To4 => 2,
            Self::Dan1To3 => 8,
            Self::Dan4To6 => 14,
            Self::Dan7Plus => 19,
            Self::FullPower => 20,
        }
    }

    pub fn depth_limit(self) -> i64 {
        match self {
            Self::BeginnerTo10Kyu => 1,
            Self::Kyu5To9 => 2,
            Self::Kyu1To4 => 3,
            Self::Dan1To3 | Self::Dan4To6 | Self::Dan7Plus | Self::FullPower => 0,
        }
    }

    pub fn nodes_limit(self) -> i64 {
        match self {
            Self::BeginnerTo10Kyu
            | Self::Kyu5To9
            | Self::Kyu1To4
            | Self::Dan7Plus
            | Self::FullPower => 0,
            Self::Dan1To3 => 12_000,
            Self::Dan4To6 => 65_000,
        }
    }

    pub fn option_values(self) -> [(&'static str, i64); 3] {
        [
            (SKILL_LEVEL_OPTION, self.skill_level()),
            (DEPTH_LIMIT_OPTION, self.depth_limit()),
            (NODES_LIMIT_OPTION, self.nodes_limit()),
        ]
    }

    /// 選択したレベルの値をエンジンのオプションへ書き込む。
    /// エンジンが spin オプションとして定義している場合は min/max に収める。
    pub fn apply(self, options: &mut BTreeMap<String, String>, defs: &[UsiOption]) {
        for (name, value) in self.option_values() {
            let value = match defs.iter().find(|def| def.name == name) {
                Some(def) => match &def.kind {
                    UsiOptionKind::Spin { min, max, .. } => value.clamp(*min, *max),
                    _ => continue,
                },
                None => value,
            };
            options.insert(name.to_string(), value.to_string());
        }
    }

    /// 現在のオプション（未設定ならエンジンの既定値）がプリセットと一致する
    /// レベルを返す。どのオプションも公開されていなければ `None`。
    pub fn from_options(defs: &[UsiOption], options: &BTreeMap<String, String>) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|level| level.matches_options(defs, options))
    }

    fn matches_options(self, defs: &[UsiOption], options: &BTreeMap<String, String>) -> bool {
        let mut compared = false;
        for (name, wanted) in self.option_values() {
            let def = defs.iter().find(|def| def.name == name);
            if let Some(def) = def
                && !matches!(def.kind, UsiOptionKind::Spin { .. })
            {
                continue;
            }
            let Some(actual) = options
                .get(name)
                .cloned()
                .or_else(|| def.and_then(UsiOption::default_value))
            else {
                continue;
            };
            let expected = match def {
                Some(def) => match &def.kind {
                    UsiOptionKind::Spin { min, max, .. } => wanted.clamp(*min, *max),
                    _ => wanted,
                },
                None => wanted,
            };
            let Ok(actual) = actual.parse::<i64>() else {
                return false;
            };
            if actual != expected {
                return false;
            }
            compared = true;
        }
        compared
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spin(name: &str, default: i64, min: i64, max: i64) -> UsiOption {
        UsiOption {
            name: name.to_string(),
            kind: UsiOptionKind::Spin { default, min, max },
        }
    }

    #[test]
    fn presets_match_the_table_ranges() {
        let ranges = [
            (StrengthLevel::BeginnerTo10Kyu, 0..=0, 1..=1, 0..=0),
            (StrengthLevel::Kyu5To9, 0..=0, 1..=2, 0..=0),
            (StrengthLevel::Kyu1To4, 1..=3, 2..=3, 0..=0),
            (StrengthLevel::Dan1To3, 5..=10, 0..=0, 5_000..=20_000),
            (StrengthLevel::Dan4To6, 12..=16, 0..=0, 30_000..=100_000),
            (StrengthLevel::Dan7Plus, 18..=19, 0..=0, 0..=0),
            (StrengthLevel::FullPower, 20..=20, 0..=0, 0..=0),
        ];
        assert_eq!(StrengthLevel::ALL.len(), ranges.len());
        for (level, skill, depth, nodes) in ranges {
            assert!(skill.contains(&level.skill_level()), "{level:?} skill");
            assert!(depth.contains(&level.depth_limit()), "{level:?} depth");
            assert!(nodes.contains(&level.nodes_limit()), "{level:?} nodes");
        }
    }

    #[test]
    fn apply_overwrites_previous_limits() {
        let defs = vec![
            spin(SKILL_LEVEL_OPTION, 20, 0, 20),
            spin(DEPTH_LIMIT_OPTION, 0, 0, 100),
            spin(NODES_LIMIT_OPTION, 0, 0, 10_000_000),
        ];
        let mut options = BTreeMap::new();

        StrengthLevel::Dan1To3.apply(&mut options, &defs);
        assert_eq!(options.get("SkillLevel").map(String::as_str), Some("8"));
        assert_eq!(options.get("DepthLimit").map(String::as_str), Some("0"));
        assert_eq!(options.get("NodesLimit").map(String::as_str), Some("12000"));

        StrengthLevel::Kyu5To9.apply(&mut options, &defs);
        assert_eq!(options.get("SkillLevel").map(String::as_str), Some("0"));
        assert_eq!(options.get("DepthLimit").map(String::as_str), Some("2"));
        assert_eq!(options.get("NodesLimit").map(String::as_str), Some("0"));
        assert_eq!(
            StrengthLevel::from_options(&defs, &options),
            Some(StrengthLevel::Kyu5To9)
        );
    }

    #[test]
    fn apply_clamps_to_engine_ranges_and_works_without_defs() {
        let defs = vec![spin(SKILL_LEVEL_OPTION, 20, 0, 18)];
        let mut options = BTreeMap::new();
        StrengthLevel::FullPower.apply(&mut options, &defs);
        assert_eq!(options.get("SkillLevel").map(String::as_str), Some("18"));
        assert_eq!(options.get("DepthLimit").map(String::as_str), Some("0"));
        assert_eq!(options.get("NodesLimit").map(String::as_str), Some("0"));
    }

    #[test]
    fn from_options_uses_defaults_and_rejects_manual_values() {
        let defs = vec![
            spin(SKILL_LEVEL_OPTION, 20, 0, 20),
            spin(DEPTH_LIMIT_OPTION, 0, 0, 100),
            spin(NODES_LIMIT_OPTION, 0, 0, 10_000_000),
        ];
        let mut options = BTreeMap::new();
        assert_eq!(
            StrengthLevel::from_options(&defs, &options),
            Some(StrengthLevel::FullPower)
        );

        options.insert("SkillLevel".to_string(), "7".to_string());
        assert_eq!(StrengthLevel::from_options(&defs, &options), None);

        let mut only_skill = BTreeMap::new();
        only_skill.insert("SkillLevel".to_string(), "20".to_string());
        let defs = vec![spin(SKILL_LEVEL_OPTION, 20, 0, 20)];
        assert_eq!(
            StrengthLevel::from_options(&defs, &only_skill),
            Some(StrengthLevel::FullPower)
        );
    }
}
