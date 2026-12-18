use anyhow::{Context, Result, anyhow};
use std::{fs, path::Path};

use crate::{
    contest::SubmissionInfo,
    judge::{Judge, atcoder::AtCoder, yukicoder::Yukicoder},
};

pub fn submit(path: &Path) -> Result<()> {
    let judge = detect_judge(path)?;
    match judge {
        Judge::AtCoder => {
            let atcoder = AtCoder::new()?;
            atcoder.submit(path)
        }
        Judge::Yukicoder => {
            let yukicoder = Yukicoder::new()?;
            yukicoder.submit(path)
        }
        _ => todo!(),
    }
}

fn detect_judge(path: &Path) -> Result<Judge> {
    let info_path = path
        .parent()
        .ok_or(anyhow!("Problem directory not found."))?
        .join("problem.toml");
    let info = fs::read_to_string(info_path).context("problem.toml not found. Check -p option.")?;
    let info: SubmissionInfo =
        toml::from_str(&info).context("Failed to convert contest information from toml.")?;

    Ok(match info {
        SubmissionInfo::AtCoder { .. } => Judge::AtCoder,
        SubmissionInfo::Yukicoder { .. } => Judge::Yukicoder,
        SubmissionInfo::Codeforces => Judge::Codeforces,
    })
}
