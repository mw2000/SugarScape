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
const COLUMNS: [(&str, Column); 18] = [
    ("tick", Column::Count(|row| row.tick.into())),
    ("population", Column::Count(|row| row.population.into())),
    ("available", Column::Count(|row| row.available)),
    ("harvested", Column::Count(|row| row.harvested)),
    ("consumed", Column::Count(|row| row.consumed)),
    ("expired", Column::Count(|row| row.expired)),
    ("regenerated", Column::Count(|row| row.regenerated)),
    ("destroyed", Column::Count(|row| row.destroyed)),
    ("deaths", Column::Count(|row| row.deaths.into())),
    ("death_rate", Column::Real(|row| row.death_rate)),
    ("mean_wealth", Column::Real(|row| row.mean_wealth)),
    ("median_wealth", Column::Real(|row| row.median_wealth)),
    ("p10_wealth", Column::Real(|row| row.p10_wealth)),
    ("p90_wealth", Column::Real(|row| row.p90_wealth)),
    ("gini", Column::Real(|row| row.gini)),
    ("theil", Column::Real(|row| row.theil)),
    ("bottom_half_share", Column::Real(|row| row.bottom_half_share)),
    ("poverty_rate", Column::Real(|row| row.poverty_rate)),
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
