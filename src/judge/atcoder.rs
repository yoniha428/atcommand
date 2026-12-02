use crate::add;
use crate::contest::{SubmissionInfo, TestCase};
use crate::{config, util};
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue};
use scraper::Selector;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::str::FromStr;
use std::{fs, path::Path, thread, time::Duration};
use url::Url;

#[derive(Serialize, Deserialize)]
struct AtCoderSession {
    // AtCoderのセッション情報の型
    revel_session: String,
}

pub struct AtCoder {
    base_url: Url,
    client: reqwest::blocking::Client,
}

impl AtCoder {
    pub fn new() -> Result<Self> {
        let session = Self::load_session()?;
        let mut headers = HeaderMap::new();
        let mut value = HeaderValue::from_str(&format!("REVEL_SESSION={}", session.revel_session))?;
        value.set_sensitive(true);
        headers.insert(reqwest::header::COOKIE, value);
        Ok(Self {
            base_url: Url::from_str("https://atcoder.jp").unwrap(),
            client: Client::builder()
                .default_headers(headers)
                .user_agent("atcommand/0.1 (https://github.com/yoniha428/atcommand)")
                .build()?,
        })
    }

    pub fn add_contest(&self, contest_name: &str, lang: Option<&str>) -> Result<()> {
        let contest_name = &Self::parse_contest_id(contest_name)?;
        // 問題の名前とURLを取得する
        let problems = self.fetch_problem_id(contest_name)?;

        // コンテストのディレクトリのパスを作成する
        let contest_path = format!("./{}", contest_name);
        let contest_path = Path::new(&contest_path);

        // もうあるならエラー
        ensure!(
            !contest_path.exists(),
            "Directory {} already exists.",
            contest_path.to_string_lossy()
        );

        // ディレクトリ作成
        util::ensure_dir(contest_path)?;

        for (dir_name, problem_id) in problems.iter() {
            self.add_problem(contest_name, problem_id, dir_name, lang)?;
        }
        Ok(())
    }

    pub fn add_problem(
        &self,
        contest_id: &str,
        problem_id: &str,
        dir_name: &str,
        lang: Option<&str>,
    ) -> Result<()> {
        let problem_path = PathBuf::from(&format!("./{contest_id}/{dir_name}"));
        let url = self
            .base_url
            .join(&format!("contests/{contest_id}/tasks/{problem_id}"))?;
        let samples = self.fetch_problem_samples(&url)?;
        let template = config::template_from_name(lang)?;
        let submission_info = SubmissionInfo::AtCoder {
            contest_id: contest_id.to_owned(),
            problem_id: problem_id.to_owned(),
            language_id: template.atcoder_language_id.clone(),
        };
        add::add_problem(problem_path, samples, template, submission_info)
    }

    pub fn submit(&self, path: PathBuf) -> Result<()> {
        // コードを取得する
        let code = fs::read_to_string(&path)?;

        // problem.tomlを取得する
        let info_path = path
            .parent()
            .ok_or(anyhow!("Contest folder not found"))?
            .join("problem.toml");
        let info =
            fs::read_to_string(info_path).context("contest.toml not found. Check -p option.")?;
        let info: SubmissionInfo =
            toml::from_str(&info).context("Failed to convert contest information from toml.")?;
        let SubmissionInfo::AtCoder {
            contest_id,
            problem_id,
            language_id,
        } = info
        else {
            bail!("This problem is not configured for AtCoder.");
        };
        let language_id = language_id.ok_or(anyhow!("Language ID for AtCoder is not set."))?;

        // WebClientを作り、csrf_tokenを取得する
        let client = &self.client;
        let submit_url = self
            .base_url
            .join(&format!("contests/{contest_id}/submit"))?;
        let res = client
            .get(self.base_url.join(submit_url.as_str())?)
            .send()
            .context("Failed to open submission page.")?;

        if res.url().as_str().contains("login") {
            bail!(r#"You need to login to submit. See `atc config cookie-dir`"#);
        }

        let text = res.text()?;
        let html = scraper::Html::parse_document(&text);
        let selector = Selector::parse(r#"input[name="csrf_token"]"#).unwrap();
        let token = html
            .select(&selector)
            .next()
            .and_then(|el| el.value().attr("value"))
            .context("csrf_token not found.")?;

        // パラメータをまとめて送信
        let params = [
            ("data.TaskScreenName", &problem_id),
            ("data.LanguageId", &language_id),
            ("sourceCode", &code),
            ("csrf_token", &token.into()),
        ];
        let res = client
            .post(submit_url.as_str())
            .form(&params)
            .send()
            .context("Failed to post your code.")?;

        let url = res.url().as_str().to_owned();
        let text = res.text()?;

        // Permisson deniedでもNot Foundを含んでしまうので、先に検出
        if text.contains("Permission") {
            bail!("Permission denied. (Not registered or Not started yet?)");
        }
        if text.contains("Not Found") {
            bail!("Submit url not found. See contest.toml");
        }

        if url.contains("submissions") {
            open::that(url)?;
            Ok(())
        } else {
            bail!("Failed to submit. (Not in contest?)")
        }
    }

    fn load_session() -> Result<AtCoderSession> {
        let session_path = config::data_dir()?;
        util::ensure_dir(&session_path)?;
        let session_path = session_path.join("atcoder.toml");
        util::write_if_empty(
            &session_path,
            &toml::to_string(&AtCoderSession {
                revel_session: "".to_owned(),
            })
            .unwrap(),
        )?;
        let session = fs::read_to_string(&session_path)?;
        let session: AtCoderSession = toml::from_str(&session).context(
            "Failed to load AtCoder cookie. Please check atcoder.toml in data directory of atcommand.",
        )?;

        if session.revel_session.is_empty() {
            eprintln!(
                "Warning: AtCoder session is empty. Please check atcoder.toml in data directory of atcommand."
            );
        }

        Ok(session)
    }

    fn parse_contest_id(target: &str) -> Result<String> {
        match Url::parse(target) {
            Ok(url) => {
                ensure!(
                    url.host_str() == Some("atcoder.jp"),
                    "Expected an AtCoder contest URL."
                );

                let mut segments = url.path_segments().context("Invalid AtCoder URL.")?;

                ensure!(
                    segments.next() == Some("contests"),
                    "URL must be an AtCoder contest URL."
                );

                let id = segments
                    .next()
                    .filter(|segment| !segment.is_empty())
                    .context("Contest ID not found in URL.")?;

                Ok(id.to_owned())
            }
            Err(url::ParseError::RelativeUrlWithoutBase) => {
                ensure!(
                    !target.is_empty()
                        && target != "."
                        && target != ".."
                        && !target.contains('/')
                        && !target.contains('\\'),
                    "Expected a contest ID or an AtCoder contest URL."
                );

                Ok(target.to_owned())
            }
            Err(err) => Err(err.into()),
        }
    }

    // Returns (dir_name, problem_id)
    fn fetch_problem_id(&self, contest_name: &str) -> Result<Vec<(String, String)>> {
        let url = self
            .base_url
            .join(&format!("contests/{contest_name}/tasks"))?;
        let document = self.fetch_document(&url)?;
        let text = document.html();
        if !(text.contains("Sign Out") || text.contains("ログアウト")) {
            eprintln!("Not logged in. (Session expired?)");
        }

        let tr_selector = Selector::parse("table tbody tr").unwrap();
        let td_selector = Selector::parse("td").unwrap();
        let a_selector = Selector::parse("a").unwrap();

        let urls = document
            .select(&tr_selector)
            .filter_map(|tr| {
                let tds: Vec<_> = tr.select(&td_selector).collect();
                if tds.len() < 2 {
                    return None;
                }

                // 1列目: 問題記号 (A, B, C...)
                let label = tds[0]
                    .select(&a_selector)
                    .next()?
                    .inner_html()
                    .to_ascii_lowercase();

                // 2列目: タイトル + URL
                let a = tds[1].select(&a_selector).next()?;
                let href = a.value().attr("href")?;

                let href_path = href.split(['?', '#']).next()?;
                let prefix = format!("/contests/{contest_name}/tasks/");
                let problem_id = href_path.strip_prefix(&prefix)?.split('/').next()?;

                if problem_id.is_empty() {
                    return None;
                }

                Some((label, problem_id.to_owned()))
            })
            .collect();
        Ok(urls)
    }
    fn fetch_problem_samples(&self, url: &Url) -> Result<Vec<TestCase>> {
        let document = self.fetch_document(url)?;

        // 入出力例をフィルター
        let section_selector = Selector::parse("div.part > section").unwrap();
        let h3_selector = Selector::parse("h3").unwrap();
        let pre_selector = Selector::parse("pre").unwrap();
        let elements = document.select(&section_selector);
        let inputs: Vec<String> = elements
            .clone()
            .filter_map(|element| {
                let h3 = element.select(&h3_selector).next()?.inner_html();
                if !h3.starts_with("入力例") {
                    return None;
                }
                let pre = element.select(&pre_selector).next()?.inner_html();
                let pre = html_escape::decode_html_entities(&pre).into_owned();
                Some(pre)
            })
            .collect();
        let outputs: Vec<String> = elements
            .filter_map(|element| {
                let h3 = element.select(&h3_selector).next()?.inner_html();
                if !h3.starts_with("出力例") {
                    return None;
                }
                let pre = element.select(&pre_selector).next()?.inner_html();
                let pre = html_escape::decode_html_entities(&pre).into_owned();
                Some(pre)
            })
            .collect();
        if inputs.len() != outputs.len() {
            bail!("Length of sample(input and output) must same.");
        }
        let samples = inputs
            .into_iter()
            .zip(outputs)
            .map(|(input, output)| TestCase { input, output })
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
