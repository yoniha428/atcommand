use anyhow::{Context, Result};
use std::{fs, path::PathBuf};

use crate::{
    contest::SubmissionInfo,
    judge::{Judge, atcoder::AtCoder},
};

pub fn submit(path: PathBuf) -> Result<()> {
    // 当然分岐が必要だがとりあえずAtCoderにしておく
    // infoに追加する形になると思う
    let judge = detect_judge(&path)?;
    match judge {
        Judge::AtCoder => {
            let atcoder = AtCoder::new()?;
            atcoder.submit(path)
        }
        _ => todo!(),
    }
}

fn detect_judge(path: &PathBuf) -> Result<Judge> {
    let info_path = path.join("problem.toml");
    let info = fs::read_to_string(info_path).context("problem.toml not found. Check -p option.")?;
    let info: SubmissionInfo =
        toml::from_str(&info).context("Failed to convert contest information from toml.")?;

    Ok(match info {
        SubmissionInfo::AtCoder { .. } => Judge::AtCoder,
        SubmissionInfo::Yukicoder { .. } => Judge::Yukicoder,
    })
}
