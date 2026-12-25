use std::fmt::Write as _;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use parquet::column::writer::ColumnWriter;
use parquet::errors::{ParquetError, Result};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;

use crate::Metrics;

/// How a column reads its value from a row.
enum Column {
    Count(fn(&Metrics) -> u64),
    Real(fn(&Metrics) -> f64),
}

/// Every column of the file, in order.
const COLUMNS: [(&str, Column); 53] = [
    ("tick", Column::Count(|row| row.tick.into())),
    ("population", Column::Count(|row| row.population.into())),
    ("descendants", Column::Count(|row| row.descendants.into())),
    ("births", Column::Count(|row| row.births.into())),
    ("deaths", Column::Count(|row| row.deaths.into())),
    ("deals", Column::Count(|row| row.deals)),
    ("sugar_available", Column::Count(|row| row.available[0])),
    ("spice_available", Column::Count(|row| row.available[1])),
    ("sugar_harvested", Column::Count(|row| row.harvested[0])),
    ("spice_harvested", Column::Count(|row| row.harvested[1])),
    ("sugar_consumed", Column::Count(|row| row.consumed[0])),
    ("spice_consumed", Column::Count(|row| row.consumed[1])),
    ("sugar_expired", Column::Count(|row| row.expired[0])),
    ("spice_expired", Column::Count(|row| row.expired[1])),
    ("sugar_regenerated", Column::Count(|row| row.regenerated[0])),
    ("spice_regenerated", Column::Count(|row| row.regenerated[1])),
    ("sugar_destroyed", Column::Count(|row| row.destroyed[0])),
    ("spice_destroyed", Column::Count(|row| row.destroyed[1])),
    ("sugar_inherited", Column::Count(|row| row.inherited[0])),
    ("spice_inherited", Column::Count(|row| row.inherited[1])),
    ("sugar_traded", Column::Count(|row| row.traded[0])),
    ("spice_traded", Column::Count(|row| row.traded[1])),
    ("sugar_endowed", Column::Count(|row| row.endowed[0])),
    ("spice_endowed", Column::Count(|row| row.endowed[1])),
    ("sugar_sold", Column::Count(|row| row.sold[0])),
    ("spice_sold", Column::Count(|row| row.sold[1])),
    ("sugar_revenue", Column::Count(|row| row.revenue[0])),
    ("spice_revenue", Column::Count(|row| row.revenue[1])),
    ("treasury", Column::Count(|row| row.treasury)),
    ("sales_tax", Column::Count(|row| row.sales_tax)),
    ("income_tax", Column::Count(|row| row.income_tax)),
    ("wealth_tax", Column::Count(|row| row.wealth_tax)),
    ("estate_tax", Column::Count(|row| row.estate_tax)),
    ("escheated", Column::Count(|row| row.escheated)),
    ("transferred", Column::Count(|row| row.transferred)),
    ("issued", Column::Count(|row| row.issued)),
    ("uncollected", Column::Count(|row| row.uncollected)),
    ("shortfall", Column::Count(|row| row.shortfall)),
    ("death_rate", Column::Real(|row| row.death_rate)),
    ("mean_wealth", Column::Real(|row| row.mean_wealth)),
    ("median_wealth", Column::Real(|row| row.median_wealth)),
    ("p10_wealth", Column::Real(|row| row.p10_wealth)),
    ("p90_wealth", Column::Real(|row| row.p90_wealth)),
    ("gini", Column::Real(|row| row.gini)),
    ("theil", Column::Real(|row| row.theil)),
    ("bottom_half_share", Column::Real(|row| row.bottom_half_share)),
    ("poverty_rate", Column::Real(|row| row.poverty_rate)),
    ("welfare", Column::Real(|row| row.welfare)),
    ("mean_cash", Column::Real(|row| row.mean_cash)),
    ("cash_gini", Column::Real(|row| row.cash_gini)),
    ("sugar_price", Column::Real(|row| row.sugar_price)),
    ("spice_price", Column::Real(|row| row.spice_price)),
    ("persistence", Column::Real(|row| row.persistence)),
];

impl Metrics {
    /// Write one run's rows to a new Parquet file.
    ///
    /// # Errors
    ///
    /// Fails if the file exists or cannot be written.
    pub fn write_parquet(path: &Path, rows: &[Self]) -> Result<()> {
        let mut message = String::from("message ticks {");
        for (name, column) in &COLUMNS {
            let field = match column {
                Column::Count(_) => format!(" required int64 {name} (INTEGER(64,false));"),
                Column::Real(_) => format!(" required double {name};"),
            };
            message.write_str(&field).expect("writing to a string cannot fail");
        }
        message.push('}');

        let schema = Arc::new(parse_message_type(&message)?);
        let file = File::create_new(path)?;
        let properties = Arc::new(WriterProperties::default());
        let mut writer = SerializedFileWriter::new(file, schema, properties)?;
        let mut group = writer.next_row_group()?;
        for (name, column) in &COLUMNS {
            let mut target = group.next_column()?.expect("the schema lists every column");
            match (column, target.untyped()) {
                (Column::Count(read), ColumnWriter::Int64ColumnWriter(typed)) => {
                    let values: Vec<i64> = rows.iter().map(|row| read(row).cast_signed()).collect();
                    typed.write_batch(&values, None, None)?;
                }
                (Column::Real(read), ColumnWriter::DoubleColumnWriter(typed)) => {
                    let values: Vec<f64> = rows.iter().map(read).collect();
                    typed.write_batch(&values, None, None)?;
                }
                _ => return Err(ParquetError::General(format!("unexpected type for {name}"))),
            }
            target.close()?;
        }
        group.close()?;
        writer.close()?;
        Ok(())
    }
}
