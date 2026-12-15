//! `~/.csman` 下的 YAML 数据模型。
//!
//! 字段结构对齐 Python 版 `registry.py` / `connections.py` / `editors.py`，
//! 只是把“解析后”的结果整理成方便界面直接使用的形式。

mod config;
mod connections;
mod entities;
mod files;
mod justfile;
mod write;

pub use entities::*;
pub use files::*;
pub use justfile::*;
pub use config::*;
pub use connections::*;
pub use write::*;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_yaml::Value;

use crate::theme::DEFAULT_LOGO;
