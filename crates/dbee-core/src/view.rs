//! How a result is shown in a conversation.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A column of a result, with the name people read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ViewColumn {
    /// Its name in the result.
    pub name: String,
    /// What to show instead of the name.
    pub header: Option<String>,
}

/// The shape of a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    /// Compares categories.
    Bar,
    /// Follows a value, usually over time.
    Line,
    /// A line with its area filled.
    Area,
    /// The parts of a whole.
    Pie,
}

/// What a result is shown as. It names columns and never holds rows, so it can
/// be saved, and drawn again once its query runs again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ResultView {
    /// Some columns of the result, in this order.
    Table {
        /// What the table is about.
        title: Option<String>,
        /// The columns to show.
        columns: Vec<ViewColumn>,
    },
    /// A chart of the result.
    Chart {
        /// What the chart is about.
        title: Option<String>,
        /// Its shape.
        kind: ChartKind,
        /// The categories or moments, the names of the slices in a pie.
        x: ViewColumn,
        /// The columns with the numbers, one series each.
        series: Vec<ViewColumn>,
        /// Splits the only series into one for each value of this column.
        split: Option<ViewColumn>,
    },
}
