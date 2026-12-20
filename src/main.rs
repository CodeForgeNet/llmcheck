#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

use llmcheck::Error;
use llmcheck::input::{DEFAULT_MAX_BYTES, read_input};
use llmcheck::report::{Format, format_report, format_syntax_error};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFormat {
    Text,
    Json,
}

impl From<CliFormat> for Format {
    fn from(f: CliFormat) -> Self {
        match f {
            CliFormat::Text => Format::Text,
            CliFormat::Json => Format::Json,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "llmcheck",
    version,
    about = "Validate LLM output against a JSON Schema"
)]
struct Cli {
    /// JSON Schema file to validate against
    #[arg(long, value_name = "FILE")]
    schema: PathBuf,

    /// Input JSON file to validate (omit or pass '-' for stdin)
    #[arg(value_name = "INPUT")]
    input: Option<PathBuf>,

    /// Output format
    #[arg(long, value_enum, default_value_t = CliFormat::Text)]
    format: CliFormat,

    /// Maximum input size in bytes
    #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_BYTES)]
    max_bytes: usize,
}

fn run(cli: &Cli) -> Result<bool, Error> {
    let schema_text = read_input(Some(&cli.schema), DEFAULT_MAX_BYTES)?;
    let input_text = read_input(cli.input.as_deref(), cli.max_bytes)?;
    let report = llmcheck::check(&input_text, &schema_text)?;
    let format = Format::from(cli.format);
    println!("{}", format_report(&report, format));
    Ok(report.valid)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let format = Format::from(cli.format);
    match run(&cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(Error::Syntax(ref se)) => {
            println!("{}", format_syntax_error(se, format));
            ExitCode::from(1)
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(err.exit_code() as u8)
        }
    }
}
