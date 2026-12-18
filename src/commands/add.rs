use crate::config::{self, Template};
use crate::contest::{SubmissionInfo, TestCase};
use crate::judge::{
    Judge, atcoder::AtCoder, codeforces::Codeforces, detect_judge, yukicoder::Yukicoder,
};
use crate::util;
use anyhow::{Context, Result, ensure};
use std::fs;
use std::path::PathBuf;

// libから呼ぶ用
pub fn add(target: &str, lang: Option<&str>) -> Result<()> {
    let judge = detect_judge(target)?;
    let template = config::template_from_name(lang)?;
    match judge {
        Judge::AtCoder => {
            let atcoder = AtCoder::new()?;
            atcoder.add(target, &template)
        }
        Judge::Codeforces => {
            let codeforces = Codeforces::new()?;
            codeforces.add(target, &template)
        }
        Judge::Yukicoder => {
            let yukicoder = Yukicoder::new()?;
            yukicoder.add(target, &template)
        }
    }
}

// judge/から呼ぶ用
pub fn add_problem(
    dir: PathBuf,
    sample: Vec<TestCase>,
    template: &Template,
    submission_info: SubmissionInfo,
) -> Result<()> {
    // 問題のディレクトリを作り、提出用情報を書き込む
    ensure!(
        !dir.exists(),
        "{:?} already exists. If you still want to add, please delete directory.",
        dir
    );
    util::ensure_dir(&dir)?;
    fs::write(
        dir.join("problem.toml"),
        toml::to_string_pretty(&submission_info)
            .context("Failed to convert submission info to toml")?,
    )?;

    // テンプレートを書き込む
    let template_code = fs::read(&template.path).with_context(|| {
        format!(
            "Failed to read template code from {}",
            template.path.to_string_lossy()
        )
    })?;
    let template_code = String::from_utf8_lossy(&template_code);
    let code_path = dir.join(
        template
            .path
            .file_name()
            .context("Template file's path is a directory.")?,
    );
    util::echo(&template_code, &code_path)?;
    println!("{}", code_path.to_string_lossy());

    // テストケースを書き込む
    let test_dir = dir.join("test");
    util::ensure_dir(&test_dir)?;
    for (i, TestCase { input, output }) in sample.iter().enumerate() {
        let input_path = test_dir.join(format!("{:02}-in.txt", i + 1));
        fs::write(input_path, input)?;
        let output_path = test_dir.join(format!("{:02}-out.txt", i + 1));
        fs::write(output_path, output)?;
    }

    Ok(())
}
