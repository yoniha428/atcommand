mod commands;
mod config;
pub mod contest;
pub mod judge;
pub mod util;

use crate::commands::{add, submit, test};
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Add contest directory and download sample case.
    Add {
        /// Name of the contest or problem (e.g. abc001, https://atcoder.jp/contests/abc001, https://yukicoder.me/problems/no/1).
        target: String,

        /// Language name (e.g. "cpp", "rust", "python") (must be added before) (settled to default if not used).
        #[arg(short, long)]
        lang: Option<String>,
    },
    /// Test your code with sample case.
    Test {
        /// Command to run your code (e.g. "./abc001/a/a.out" or "python ./abc001/a/main.py").
        #[arg(short, long)]
        exec_command: String,

        /// Path to sample case directory (e.g. "./abc001/a").
        #[arg(short, long)]
        dir: PathBuf,

        /// Option to use exact judge (Error judge is on by default).
        #[arg(long)]
        exact: bool,

        /// Value of epsilon for error judge.
        #[arg(long)]
        eps: Option<f64>,
    },
    /// Submit your code to judge server.
    Submit {
        /// Path to your code to submit.
        path: PathBuf,
    },
    /// Change configurations.
    Config {
        #[command(subcommand)]
        subcommand: ConfigCommand,
    },
}

#[derive(Subcommand, Debug)]
enum ConfigCommand {
    /// Print language list.
    LangList,
    /// Add new language.
    AddLang {
        /// Language name (e.g. "cpp", "rust", "py")
        #[arg(short, long)]
        lang: String,

        /// Path to your template file (e.g. "./template/main.cpp")
        #[arg(short, long)]
        path: PathBuf,

        /// Language id assigned by AtCoder
        #[arg(long)]
        atcoder_language_id: Option<String>,

        /// Language id assigned by yukicoder
        #[arg(long)]
        yukicoder_language_id: Option<String>,

        /// Language id assigned by AOJ
        #[arg(long)]
        aoj_language_id: Option<String>,
    },
    /// Delete language.
    DeleteLang {
        /// Language name (e.g. "cpp", "rust", "python")
        lang: String,
    },
    /// Set default language
    DefaultLang {
        /// Language name (e.g. "cpp", "rust", "python")
        lang: String,
    },
    /// Print the path of configuration file.
    ConfigDir,
    /// Print the path of cookie file.
    CookieDir,
}

// const ATCODER_BASE_URL: &str = "https://atcoder.jp";

pub fn main() -> Result<()> {
    let config = config::config()?;

    let command = Args::parse().command;
    match command {
        Commands::Add { target, lang } => {
            // let (path, id) = config::lang_path_id(lang, config)?;
            add::add(&target, lang.as_deref())?;
        }
        Commands::Test {
            exec_command,
            dir,
            exact,
            eps,
        } => {
            test::test(&exec_command, &dir, exact, eps)?;
        }
        Commands::Submit { path } => {
            submit::submit(path.as_path())?;
        }
        Commands::Config { subcommand } => match subcommand {
            ConfigCommand::LangList => {
                config::print_lang_list(&config);
            }
            ConfigCommand::AddLang {
                lang,
                path,
                atcoder_language_id,
                yukicoder_language_id,
                aoj_language_id,
            } => {
                let config = config::add_lang(
                    &lang,
                    &path,
                    &config,
                    atcoder_language_id,
                    yukicoder_language_id,
                    aoj_language_id,
                )?;
                config::write_config(&config)?;
            }
            ConfigCommand::DeleteLang { lang } => {
                let config = config::delete_lang(&lang, &config);
                config::write_config(&config)?;
            }
            ConfigCommand::DefaultLang { lang } => {
                let config = config::set_default_lang(&lang, &config);
                config::write_config(&config)?;
            }
            ConfigCommand::ConfigDir => {
                config::print_config_dir()?;
            }
            ConfigCommand::CookieDir => {
                config::print_session_dir()?;
            }
        },
    }

    Ok(())
}
