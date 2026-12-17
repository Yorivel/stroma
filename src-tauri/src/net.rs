//! Downloads: the one HTTP client set-up and the one streamed download with progress, shared by updates
//! (`update.rs`) and the tools Stroma fetches (`tools.rs`). Callers turn the errors into their own (without the
//! address, which can be long and says nothing to the user).

use std::time::Duration;

/// How long a server may say nothing before a request is given up.
const SILENCE: Duration = Duration::from_secs(30);

/// An HTTP client that names Stroma and its version. It gives up on a server that goes silent, not on a slow one: a
/// download takes as long as the connection needs.
pub fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(format!("Stroma/{} (Windows)", env!("CARGO_PKG_VERSION")))
        .connect_timeout(SILENCE)
        .read_timeout(SILENCE)
        .build()
}

/// Downloads `url` into memory, telling `progress` each new whole percentage (0 to 100; nothing while the server
/// doesn't say how big it is).
pub async fn download(client: &reqwest::Client, url: &str, mut progress: impl FnMut(u8)) -> reqwest::Result<Vec<u8>> {
    use futures_util::StreamExt;

    let response = client.get(url).send().await?.error_for_status()?;
    let total = response.content_length().unwrap_or(0);
    let mut bytes = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    let mut stream = response.bytes_stream();
    let mut shown = 0;
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk?);
        let done = percent(bytes.len() as u64, total);
        if done != shown {
            shown = done;
            progress(done);
        }
    }
    Ok(bytes)
}

fn percent(done: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    u8::try_from((done.min(total) * 100) / total).unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_percentage() {
        assert_eq!(percent(50, 200), 25);
        assert_eq!(percent(10, 0), 0);
        assert_eq!(percent(300, 200), 100);
    }
}
