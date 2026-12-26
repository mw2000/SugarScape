use std::fmt::Write as _;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use parquet::column::writer::ColumnWriter;
use parquet::errors::{ParquetError, Result};
use parquet::file::properties::WriterProperties;
use parquet::file::reader::{FileReader as _, SerializedFileReader};
use parquet::file::writer::SerializedFileWriter;
use parquet::record::Field;
use parquet::schema::parser::parse_message_type;

use sugarscape_engine::Config;

use crate::Metrics;

/// How a column reads its value from a row.
enum Column {
    Count(fn(&Metrics) -> u64),
    Real(fn(&Metrics) -> f64),
}

/// Every column of the file, in order.
const COLUMNS: [(&str, Column); 112] = [
    ("tick", Column::Count(|row| row.tick.into())),
    ("population", Column::Count(|row| row.population.into())),
    ("descendants", Column::Count(|row| row.descendants.into())),
    ("births", Column::Count(|row| row.flows.births.into())),
    ("deaths", Column::Count(|row| row.flows.deaths.into())),
    ("deals", Column::Count(|row| row.flows.deals)),
    ("sugar_available", Column::Count(|row| row.available[0])),
    ("spice_available", Column::Count(|row| row.available[1])),
    ("sugar_harvested", Column::Count(|row| row.flows.harvested[0])),
    ("spice_harvested", Column::Count(|row| row.flows.harvested[1])),
    ("sugar_consumed", Column::Count(|row| row.flows.consumed[0])),
    ("spice_consumed", Column::Count(|row| row.flows.consumed[1])),
    ("sugar_expired", Column::Count(|row| row.flows.expired[0])),
    ("spice_expired", Column::Count(|row| row.flows.expired[1])),
    ("sugar_regenerated", Column::Count(|row| row.flows.regenerated[0])),
    ("spice_regenerated", Column::Count(|row| row.flows.regenerated[1])),
    ("sugar_destroyed", Column::Count(|row| row.flows.destroyed[0])),
    ("spice_destroyed", Column::Count(|row| row.flows.destroyed[1])),
    ("sugar_inherited", Column::Count(|row| row.flows.inherited[0])),
    ("spice_inherited", Column::Count(|row| row.flows.inherited[1])),
    ("sugar_traded", Column::Count(|row| row.flows.traded[0])),
    ("spice_traded", Column::Count(|row| row.flows.traded[1])),
    ("sugar_endowed", Column::Count(|row| row.flows.endowed[0])),
    ("spice_endowed", Column::Count(|row| row.flows.endowed[1])),
    ("sugar_sold", Column::Count(|row| row.flows.sold[0])),
    ("spice_sold", Column::Count(|row| row.flows.sold[1])),
    ("sugar_revenue", Column::Count(|row| row.flows.revenue[0])),
    ("spice_revenue", Column::Count(|row| row.flows.revenue[1])),
    ("treasury", Column::Count(|row| row.treasury)),
    ("sales_tax", Column::Count(|row| row.flows.money.sales_tax)),
    ("income_tax", Column::Count(|row| row.flows.money.income_tax)),
    ("wealth_tax", Column::Count(|row| row.flows.money.wealth_tax)),
    ("estate_tax", Column::Count(|row| row.flows.money.estate_tax)),
    ("escheated", Column::Count(|row| row.flows.money.escheated)),
    ("transferred", Column::Count(|row| row.flows.money.transferred)),
    ("issued", Column::Count(|row| row.flows.money.issued)),
    ("uncollected", Column::Count(|row| row.flows.money.uncollected)),
    ("shortfall", Column::Count(|row| row.flows.money.shortfall)),
    ("sugar_produced", Column::Count(|row| row.flows.produced[0])),
    ("spice_produced", Column::Count(|row| row.flows.produced[1])),
    ("sugar_supplied", Column::Count(|row| row.flows.supplied[0])),
    ("spice_supplied", Column::Count(|row| row.flows.supplied[1])),
    ("sugar_invested", Column::Count(|row| row.flows.invested[0])),
    ("spice_invested", Column::Count(|row| row.flows.invested[1])),
    ("sugar_stocks", Column::Count(|row| row.stocks[0])),
    ("spice_stocks", Column::Count(|row| row.stocks[1])),
    ("sugar_materials", Column::Count(|row| row.materials[0])),
    ("spice_materials", Column::Count(|row| row.materials[1])),
    ("sugar_delivered", Column::Count(|row| row.flows.delivered[0])),
    ("spice_delivered", Column::Count(|row| row.flows.delivered[1])),
    ("sugar_wholesale", Column::Count(|row| row.flows.wholesale[0])),
    ("spice_wholesale", Column::Count(|row| row.flows.wholesale[1])),
    ("sugar_used", Column::Count(|row| row.flows.used[0])),
    ("spice_used", Column::Count(|row| row.flows.used[1])),
    ("sugar_returned", Column::Count(|row| row.flows.returned[0])),
    ("spice_returned", Column::Count(|row| row.flows.returned[1])),
    ("worn", Column::Count(|row| row.flows.worn)),
    ("sugar_staked", Column::Count(|row| row.flows.staked[0])),
    ("spice_staked", Column::Count(|row| row.flows.staked[1])),
    ("sugar_refunded", Column::Count(|row| row.flows.refunded[0])),
    ("spice_refunded", Column::Count(|row| row.flows.refunded[1])),
    ("scrapped", Column::Count(|row| row.flows.scrapped)),
    ("wages", Column::Count(|row| row.flows.money.wages)),
    ("takings", Column::Count(|row| row.flows.money.takings)),
    ("dividends", Column::Count(|row| row.flows.money.dividends)),
    ("purchases", Column::Count(|row| row.flows.money.purchases)),
    ("interest", Column::Count(|row| row.flows.money.interest)),
    ("distributed", Column::Count(|row| row.flows.money.distributed)),
    ("lent", Column::Count(|row| row.flows.money.lent)),
    ("repaid", Column::Count(|row| row.flows.money.repaid)),
    ("covered", Column::Count(|row| row.flows.money.covered)),
    ("defaulted", Column::Count(|row| row.flows.money.defaulted)),
    ("staked", Column::Count(|row| row.flows.money.staked)),
    ("refunded", Column::Count(|row| row.flows.money.refunded)),
    ("deposited", Column::Count(|row| row.flows.money.deposited)),
    ("withdrawn", Column::Count(|row| row.flows.money.withdrawn)),
    ("deposit_interest", Column::Count(|row| row.flows.money.deposit_interest)),
    ("unpaid", Column::Count(|row| row.flows.money.unpaid)),
    ("firms", Column::Count(|row| row.firms.into())),
    ("tills", Column::Count(|row| row.tills)),
    ("capital", Column::Count(|row| row.capital)),
    ("debt", Column::Count(|row| row.debt)),
    ("vault", Column::Count(|row| row.vault)),
    ("deficit", Column::Count(|row| row.deficit)),
    ("deposits", Column::Count(|row| row.deposits)),
    ("employed", Column::Count(|row| row.flows.employed.into())),
    ("bankruptcies", Column::Count(|row| row.flows.bankruptcies.into())),
    ("founded", Column::Count(|row| row.flows.founded.into())),
    ("closed", Column::Count(|row| row.flows.closed.into())),
    ("employment_rate", Column::Real(|row| row.employment_rate)),
    ("mean_capital", Column::Real(|row| row.mean_capital)),
    ("mean_wage", Column::Real(|row| row.mean_wage)),
    ("income_tax_rate", Column::Real(|row| row.income_tax_rate)),
    ("death_rate", Column::Real(|row| row.death_rate)),
    ("birth_rate", Column::Real(|row| row.birth_rate)),
    ("elderly_share", Column::Real(|row| row.elderly_share)),
    ("mean_wealth", Column::Real(|row| row.mean_wealth)),
    ("median_wealth", Column::Real(|row| row.median_wealth)),
    ("p10_wealth", Column::Real(|row| row.p10_wealth)),
    ("p90_wealth", Column::Real(|row| row.p90_wealth)),
    ("gini", Column::Real(|row| row.gini)),
    ("theil", Column::Real(|row| row.theil)),
    ("bottom_half_share", Column::Real(|row| row.bottom_half_share)),
    ("top_tenth_share", Column::Real(|row| row.top_tenth_share)),
    ("top_hundredth_share", Column::Real(|row| row.top_hundredth_share)),
    ("poverty_rate", Column::Real(|row| row.poverty_rate)),
    ("welfare", Column::Real(|row| row.welfare)),
    ("mean_cash", Column::Real(|row| row.mean_cash)),
    ("cash_gini", Column::Real(|row| row.cash_gini)),
    ("sugar_price", Column::Real(|row| row.sugar_price)),
    ("spice_price", Column::Real(|row| row.spice_price)),
    ("persistence", Column::Real(|row| row.persistence)),
];

/// The values of one column, one per row.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    /// Quantities and numbers of things.
    Counts(Vec<u64>),
    /// Statistics. Not a number where a row has none.
    Reals(Vec<f64>),
}

impl Metrics {
    /// Names of all columns, in the order of the files.
    #[must_use]
    pub fn names() -> Vec<&'static str> {
        COLUMNS.iter().map(|(name, _)| *name).collect()
    }

    /// Names of the columns that a world with these settings gives a meaning, in the order of the
    /// files. A world without births has no birth rate, and one without a market no prices. Files
    /// keep every column, so that all of them have one layout.
    #[must_use]
    pub fn meaningful(config: &Config) -> Vec<&'static str> {
        COLUMNS.iter().map(|(name, _)| *name).filter(|name| Self::applies(name, config)).collect()
    }

    /// Whether the mechanism behind a column exists in a world. Columns of goods and of the dead
    /// always do.
    fn applies(name: &str, config: &Config) -> bool {
        let stem = match (name.strip_prefix("sugar_"), name.strip_prefix("spice_")) {
            (Some(stem), _) => stem,
            (_, Some(stem)) if config.spice.is_some() => stem,
            (_, Some(_)) => return false,
            _ => name,
        };
        match stem {
            "births" | "birth_rate" | "endowed" | "descendants" | "persistence" => {
                config.fertility.is_some()
            }
            "inherited" => config.inheritance,
            "deals" | "traded" => config.trade > 0,
            "mean_cash" | "cash_gini" => config.cash > 0,
            "sold" | "revenue" | "price" => config.market.is_some(),
            "treasury" | "income_tax_rate" | "sales_tax" | "income_tax" | "wealth_tax"
            | "estate_tax" | "escheated" | "transferred" | "issued" | "uncollected"
            | "shortfall" => config.government.is_some(),
            "firms" | "tills" | "stocks" | "capital" | "mean_capital" | "produced" | "supplied"
            | "invested" | "worn" | "staked" | "refunded" | "scrapped" | "wages" | "takings"
            | "dividends" | "employed" | "employment_rate" | "mean_wage" | "bankruptcies"
            | "founded" | "closed" => config.industry.is_some(),
            "debt" | "vault" | "deficit" | "interest" | "distributed" | "lent" | "repaid"
            | "covered" | "defaulted" => config.credit.is_some(),
            "materials" | "delivered" | "wholesale" | "used" | "returned" | "purchases" => {
                config.industry.is_some_and(|industry| industry.materials > 0)
            }
            "deposits" | "deposited" | "withdrawn" | "deposit_interest" | "unpaid" => {
                config.credit.is_some_and(|credit| credit.saving > 0)
            }
            _ => true,
        }
    }

    /// One column of some rows, or nothing if there is no such column.
    ///
    /// Unlike the files, which hold zeros, this marks statistics that do not exist: a price when
    /// nothing was sold, a wage without workers, a distribution among nobody.
    #[must_use]
    pub fn column(name: &str, rows: &[Self]) -> Option<Values> {
        let (name, column) = COLUMNS.iter().find(|(known, _)| *known == name)?;
        Some(match column {
            Column::Count(read) => Values::Counts(rows.iter().map(read).collect()),
            Column::Real(read) => {
                let value = |row| if Self::has(name, row) { read(row) } else { f64::NAN };
                Values::Reals(rows.iter().map(value).collect())
            }
        })
    }

    /// Whether a statistic exists in a row.
    fn has(name: &str, row: &Self) -> bool {
        match name {
            "employment_rate" | "death_rate" | "birth_rate" | "income_tax_rate" => true,
            "sugar_price" => row.flows.sold[0] > 0,
            "spice_price" => row.flows.sold[1] > 0,
            "mean_wage" => row.flows.employed > 0,
            "persistence" => row.descendants > 1,
            "cash_gini" => row.mean_cash > 0.0,
            "top_tenth_share" | "top_hundredth_share" => row.mean_wealth > 0.0,
            _ => row.population > 0,
        }
    }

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

    /// Read back a file of `write_parquet`: its number of rows, and whether its last row holds
    /// exactly what this row would be written as.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, or its columns are not those this version writes.
    pub fn check_parquet(&self, path: &Path) -> Result<(usize, bool)> {
        let reader = SerializedFileReader::new(File::open(path)?)?;
        let schema = reader.metadata().file_metadata().schema_descr();
        let names = schema.columns().iter().map(|column| column.name());
        if !names.eq(COLUMNS.iter().map(|(name, _)| *name)) {
            return Err(ParquetError::General("the columns are not those of this version".into()));
        }
        let (mut rows, mut last) = (0, None);
        for row in reader.get_row_iter(None)? {
            rows += 1;
            last = Some(row?);
        }
        let Some(last) = last else { return Ok((0, false)) };
        let same = last.get_column_iter().zip(&COLUMNS).all(|((_, field), (_, column))| {
            match (field, column) {
                (Field::ULong(value), Column::Count(read)) => *value == read(self),
                (Field::Long(value), Column::Count(read)) => value.cast_unsigned() == read(self),
                (Field::Double(value), Column::Real(read)) => {
                    value.to_bits() == read(self).to_bits()
                }
                _ => false,
            }
        });
        Ok((rows, same))
    }
}
