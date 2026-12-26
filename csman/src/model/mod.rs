//! `~/.csman` 下的 YAML 数据模型。
//!
//! 字段结构覆盖项目、连接、备忘录与脚本配置，
//! 解析后的结果整理成方便界面直接使用的形式。

mod ai_sessions;
mod config;
mod connections;
mod entities;
mod files;
mod justfile;
mod write;

pub use ai_sessions::*;
pub use config::*;
pub use connections::*;
pub use entities::*;
pub use files::*;
pub use justfile::*;
pub use write::*;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_yaml::Value;

use crate::theme::DEFAULT_LOGO;
