//! Corner-relief project-file DTOs (split from `project/params.rs`).

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CornerReliefKindDto {
    #[default]
    None,
    Dogbone,
    #[serde(rename = "t_bone", alias = "tbone", alias = "t-bone", alias = "T-bone")]
    TBone,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TBoneDirectionDto {
    #[default]
    LongEdge,
    ShortEdge,
    Horizontal,
    Vertical,
}

impl TBoneDirectionDto {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CornerReliefChoiceDto {
    None,
    Dogbone,
    #[serde(rename = "t_bone_first", alias = "tbone_first")]
    TBoneFirst,
    #[serde(rename = "t_bone_second", alias = "tbone_second")]
    TBoneSecond,
    #[serde(rename = "t_bone_x", alias = "tbone_x")]
    TBoneX,
    #[serde(rename = "t_bone_y", alias = "tbone_y")]
    TBoneY,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CornerReliefOverrideDto {
    pub at: [f64; 2],
    pub choice: CornerReliefChoiceDto,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CornerReliefDto {
    #[serde(default)]
    pub kind: CornerReliefKindDto,
    #[serde(default, skip_serializing_if = "TBoneDirectionDto::is_default")]
    pub tbone_direction: TBoneDirectionDto,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<CornerReliefOverrideDto>,
}

impl CornerReliefDto {
    pub(super) fn is_default(&self) -> bool {
        self.kind == CornerReliefKindDto::None
            && self.tbone_direction == TBoneDirectionDto::default()
            && self.overrides.is_empty()
    }
}
