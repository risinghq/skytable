const BLOCK: usize = 2880;
const CARD: usize = 80;

#[derive(Debug, Clone, PartialEq)]
pub enum Values {
    F32(Vec<f32>),
    F64(Vec<f64>),
    I64 { values: Vec<i64>, null: i64 },
    Text { values: Vec<String>, width: usize },
}

impl Values {
    fn len(&self) -> usize {
        match self {
            Values::F32(v) => v.len(),
            Values::F64(v) => v.len(),
            Values::I64 { values, .. } => values.len(),
            Values::Text { values, .. } => values.len(),
        }
    }

    fn form(&self) -> String {
        match self {
            Values::F32(_) => "E".into(),
            Values::F64(_) => "D".into(),
            Values::I64 { .. } => "K".into(),
            Values::Text { width, .. } => format!("{width}A"),
        }
    }

    fn width(&self) -> usize {
        match self {
            Values::F32(_) => 4,
            Values::F64(_) | Values::I64 { .. } => 8,
            Values::Text { width, .. } => *width,
        }
    }

    fn votable_type(&self) -> &'static str {
        match self {
            Values::F32(_) => "float",
            Values::F64(_) => "double",
            Values::I64 { .. } => "long",
            Values::Text { .. } => "char",
        }
    }

    fn write(&self, row: usize, out: &mut Vec<u8>) {
        match self {
            Values::F32(v) => out.extend_from_slice(&v[row].to_be_bytes()),
            Values::F64(v) => out.extend_from_slice(&v[row].to_be_bytes()),
            Values::I64 { values, .. } => out.extend_from_slice(&values[row].to_be_bytes()),
            Values::Text { values, width } => {
                let bytes = values[row].as_bytes();
                let used = bytes.len().min(*width);

                out.extend_from_slice(&bytes[..used]);
                out.resize(out.len() + width - used, b' ');
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleColumn {
    pub name: String,
    pub unit: Option<String>,
    pub values: Values,
}

pub fn fits_plus(columns: &[SampleColumn], info: &[(&str, &str)]) -> Vec<u8> {
    let rows = columns.first().map_or(0, |c| c.values.len());
    assert!(
        columns.iter().all(|c| c.values.len() == rows),
        "every column has the same number of rows"
    );

    let mut out = Vec::new();
    let xml = votable(columns, info);

    let mut primary = Header::default();
    primary.logical("SIMPLE", true);
    primary.integer("BITPIX", 8);
    primary.integer("NAXIS", 1);
    primary.integer("NAXIS1", xml.len() as i64);
    primary.logical("EXTEND", true);
    primary.integer("NTABLE", 1);
    primary.logical("VOTMETA", true);
    primary.finish(&mut out);

    out.extend_from_slice(xml.as_bytes());
    pad(&mut out, 0);

    let row_width: usize = columns.iter().map(|c| c.values.width()).sum();
    let mut table = Header::default();
    table.text("XTENSION", "BINTABLE");
    table.integer("BITPIX", 8);
    table.integer("NAXIS", 2);
    table.integer("NAXIS1", row_width as i64);
    table.integer("NAXIS2", rows as i64);
    table.integer("PCOUNT", 0);
    table.integer("GCOUNT", 1);
    table.integer("TFIELDS", columns.len() as i64);

    for (i, column) in columns.iter().enumerate() {
        let n = i + 1;
        table.text(&format!("TTYPE{n}"), &column.name);
        table.text(&format!("TFORM{n}"), &column.values.form());

        if let Some(unit) = &column.unit {
            table.text(&format!("TUNIT{n}"), unit);
        }

        if let Values::I64 { null, .. } = column.values {
            table.integer(&format!("TNULL{n}"), null);
        }
    }

    table.finish(&mut out);

    out.reserve(rows * row_width + BLOCK);
    for row in 0..rows {
        for column in columns {
            column.values.write(row, &mut out);
        }
    }
    pad(&mut out, 0);

    out
}

fn votable(columns: &[SampleColumn], info: &[(&str, &str)]) -> String {
    let info: String = info
        .iter()
        .map(|(name, value)| format!("<INFO name=\"{name}\" value=\"{value}\"/>"))
        .collect();

    let fields: String = columns
        .iter()
        .map(|c| {
            let unit = c
                .unit
                .as_ref()
                .map(|u| format!(" unit=\"{u}\""))
                .unwrap_or_default();
            let size = match c.values {
                Values::Text { width, .. } => format!(" arraysize=\"{width}\""),
                _ => String::new(),
            };

            format!(
                "<FIELD name=\"{}\" datatype=\"{}\"{size}{unit}/>",
                c.name,
                c.values.votable_type()
            )
        })
        .collect();

    format!(
        "<?xml version=\"1.0\"?><VOTABLE version=\"1.4\"><RESOURCE><TABLE name=\"sample\">{fields}<DATA><FITS extnum=\"1\"><STREAM/></FITS></DATA></TABLE>{info}</RESOURCE></VOTABLE>"
    )
}

#[derive(Default)]
struct Header {
    cards: Vec<u8>,
}

impl Header {
    fn card(&mut self, keyword: &str, value: &str) {
        let card = format!("{keyword:<8}= {value}");
        assert!(card.len() <= CARD, "card too long: {card}");

        self.cards
            .extend_from_slice(format!("{card:<CARD$}").as_bytes());
    }

    fn logical(&mut self, keyword: &str, value: bool) {
        self.card(keyword, &format!("{:>20}", if value { "T" } else { "F" }));
    }

    fn integer(&mut self, keyword: &str, value: i64) {
        self.card(keyword, &format!("{value:>20}"));
    }

    fn text(&mut self, keyword: &str, value: &str) {
        let quoted = format!("'{:<8}'", value.replace('\'', "''"));
        self.card(keyword, &quoted);
    }

    fn finish(mut self, out: &mut Vec<u8>) {
        self.cards
            .extend_from_slice(format!("{:<CARD$}", "END").as_bytes());
        out.extend_from_slice(&self.cards);
        pad(out, b' ');
    }
}

fn pad(out: &mut Vec<u8>, byte: u8) {
    let rest = out.len() % BLOCK;

    if rest != 0 {
        out.resize(out.len() + BLOCK - rest, byte);
    }
}
