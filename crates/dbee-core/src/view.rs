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

/// The type of a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    /// Compares categories.
    Bar,
    /// Bars of several series side by side.
    GroupedBar,
    /// Bars of several series on top of each other.
    StackedBar,
    /// Follows a value, usually over time.
    Line,
    /// Lines with their area filled, on top of each other if there are several.
    Area,
    /// The space between a low and a high value.
    RangeArea,
    /// The parts of a whole.
    Pie,
    /// A pie with a hole.
    Donut,
    /// How two numbers relate.
    Scatter,
    /// Numbers as colors in a grid.
    Heatmap,
    /// A number for each day, as colors in a calendar.
    Calendar,
    /// How the values of a column are spread.
    Histogram,
    /// How values are spread within each category.
    BoxPlot,
    /// The changes that lead to a total.
    Waterfall,
    /// Several measures around a center.
    Radar,
    /// Two groups of bars, back to back.
    Pyramid,
    /// Open, high, low and close prices.
    Candlestick,
}

/// The look of a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChartTheme {
    /// The one of dbee, light or dark like the app.
    Dbee,
    /// Like The Economist.
    Economist,
    /// Like the New York Times.
    Nyt,
    /// Like BBC News.
    Bbc,
    /// Like the figures of Nature.
    Nature,
    /// Like the slides of McKinsey.
    Mckinsey,
    /// Like Datawrapper.
    Datawrapper,
    /// Like Power BI, dark.
    Powerbi,
    /// Like Power BI, light.
    PowerbiLight,
    /// Like the apps of Apple.
    Apple,
    /// Material Design.
    Material,
    /// International Typographic Style.
    Swiss,
    /// De Stijl.
    DeStijl,
    /// Pop art.
    Pop,
    /// A comic.
    Cartoon,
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
        /// Its type.
        kind: ChartKind,
        /// The categories, moments or names of the slices. The numbers in a
        /// histogram.
        x: ViewColumn,
        /// The columns with the numbers, one series each. Low and high in a range
        /// area; open, high, low and close in a candlestick.
        series: Vec<ViewColumn>,
        /// Splits the only series into one for each value of this column.
        split: Option<ViewColumn>,
        /// Its look, or `None` for the one of dbee.
        #[serde(default)]
        theme: Option<ChartTheme>,
    },
}
