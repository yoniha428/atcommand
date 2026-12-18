use crate::add;
use crate::config::Template;
use crate::contest::{SubmissionInfo, TestCase};
use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use scraper::Selector;
use std::path::PathBuf;
use std::str::FromStr;
use std::{path::Path, thread, time::Duration};
use url::Url;

pub struct Codeforces {
    base_url: Url,
    client: reqwest::blocking::Client,
}

impl Codeforces {
    pub fn new() -> Result<Self> {
        Ok(Self {
            base_url: Url::from_str("https://codeforces.com/").unwrap(),
            client: Client::builder()
                .user_agent("atcommand/0.1 (https://github.com/yoniha428/atcommand)")
                .build()?,
        })
    }

    pub fn add(&self, target: &str, template: &Template) -> Result<()> {
        match Url::from_str(target) {
            Ok(url) => {
                let segments: Vec<_> = url
                    .path_segments()
                    .context("Invalid URL.")?
                    .filter(|segment| !segment.is_empty())
                    .collect();
                match segments.as_slice() {
                    ["contest", contest_id, "problem", problem_id] => {
                        self.add_problem(contest_id, problem_id, template)
                    }
                    ["contest", contest_id] => self.add_contest(contest_id, template),
                    _ => bail!("Not problem/contest URL."),
                }
            }
            Err(_) => bail!("URL needed for Codeforces' contest/problem."),
        }
    }

    fn add_contest(&self, contest_id: &str, template: &Template) -> Result<()> {
        // 問題のディレクトリ名とIDを取得する
        let problems = self.fetch_problem_id(contest_id)?;

        for problem_id in problems.iter() {
            self.add_problem(contest_id, problem_id, template)?;
        }
        Ok(())
    }

    fn add_problem(&self, contest_id: &str, problem_id: &str, template: &Template) -> Result<()> {
        let dir_name = problem_id.to_ascii_lowercase();
        let problem_path = PathBuf::from(&format!("./codeforces/{contest_id}/{dir_name}"));
        let url = self
            .base_url
            .join(&format!("contest/{contest_id}/problem/{problem_id}"))?;
        let samples = self.fetch_problem_samples(&url)?;
        let submission_info = SubmissionInfo::Codeforces;
        add::add_problem(problem_path, samples, template, submission_info)
    }

    pub fn submit(&self, _path: &Path) -> Result<()> {
        bail!(
            "atcommand cannot submit to Codeforces because it requires CLOUDFLARE authentication."
        )
    }

    // Returns (dir_name, problem_id)
    fn fetch_problem_id(&self, contest_id: &str) -> Result<Vec<String>> {
        let url = self.base_url.join(&format!("contest/{contest_id}"))?;
        let document = self.fetch_document(&url)?;

        let tr_selector = Selector::parse("table.problems tbody tr").unwrap();
        let a_selector = Selector::parse("td a").unwrap();

        let ids = document
            .select(&tr_selector)
            .filter_map(|tr| {
                let a = tr.select(&a_selector).next()?;
                let href = a.value().attr("href")?;
                Some(href.rsplit_once('/')?.1.to_owned())
            })
            .collect();
        Ok(ids)
    }

    fn fetch_problem_samples(&self, url: &Url) -> Result<Vec<TestCase>> {
        let document = self.fetch_document(url)?;

        // 入出力例をフィルター
        let sample_selector = Selector::parse(".sample-test").unwrap();
        let input_selector = Selector::parse(".input pre").unwrap();
        let output_selector = Selector::parse(".output pre").unwrap();
        let samples = document
            .select(&sample_selector)
            .flat_map(|sample| {
                let inputs: Vec<_> = sample
                    .select(&input_selector)
                    .map(|pre| pre.text().collect::<Vec<_>>().join("\n"))
                    .collect();
                let outputs: Vec<_> = sample
                    .select(&output_selector)
                    .map(|pre| pre.text().collect::<Vec<_>>().join("\n"))
                    .collect();

                inputs
                    .into_iter()
                    .zip(outputs)
                    .map(|(input, output)| TestCase { input, output })
            })
            .collect();

        Ok(samples)
    }

    fn fetch_document(&self, url: &Url) -> Result<scraper::Html> {
        let client = &self.client;
        for i in 0..5 {
            let response = client.get(url.as_str()).send()?;
            if response.status().is_success() {
                let body = response.text()?;
                return Ok(scraper::Html::parse_document(&body));
            }
            // ここにいる時点でエラーが出ている
            // 429以外ならエラー
            ensure!(
                response.status() == 429,
                "Failed to fetch URL {}. Status is {}, body is\n{}",
                url,
                response.status(),
                response.text()?
            );
            thread::sleep(Duration::from_millis(300 * (1 << i)));
        }
        bail!("Failed to fetch {} after retries.", url);
    }
}
