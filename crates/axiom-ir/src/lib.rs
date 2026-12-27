#![forbid(unsafe_code)]

//! Axiom IR、派生义务、限定查询和具体输入检查内部组件。

// 观察原件绑定重放限额。测试直接编译示例使用的预算，避免抄录第二份常量。
#[cfg(test)]
extern crate self as radishaxiom_ir;
#[cfg(test)]
#[path = "../examples/offline_review/limits.rs"]
pub mod offline_review_limits;

pub mod contracts;
pub mod declarations;
pub mod document;
pub mod effects;
pub mod evidence_review;
pub mod expressions;
pub mod fixtures;
pub mod host_data;
pub mod integer;
pub mod json;
pub mod migration;
pub mod nodes;
pub mod normalization;
pub mod obligations;
pub mod origins;
pub mod query;
pub mod replay;
pub mod solver;
#[doc(hidden)]
pub mod surface;
pub mod verification;
pub mod version;
