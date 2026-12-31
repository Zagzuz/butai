use common::venue::{Category, Coverage, Venue};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::mpsc,
};
use url::Url;

pub(crate) fn venue(url: &str) -> Venue {
    Venue {
        id: "synthetic".into(),
        name_ja: "見本".into(),
        name_en: "Sample".into(),
        category: Category::Cinema,
        city: "市".into(),
        address: "町".into(),
        lat: 35.0,
        lon: 135.0,
        official_url: Url::parse(url).unwrap(),
        schedule_url: Url::parse(url).unwrap(),
        coverage: Coverage::Partial,
        fetch_enabled: true,
    }
}

// Record what actually crosses the socket, including unplanned requests.
pub(crate) async fn server(responses: Vec<String>) -> (Venue, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = venue(&format!("http://{}/shows", listener.local_addr().unwrap()));
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut replies = responses.into_iter();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut request = String::new();
            while !request.ends_with("\r\n\r\n") {
                if stream.read_line(&mut request).await.unwrap() == 0 {
                    return;
                }
            }
            if let Some((_, length)) = request
                .lines()
                .filter_map(|line| line.split_once(": "))
                .find(|(key, _)| key.eq_ignore_ascii_case("Content-Length"))
            {
                let mut body = vec![0; length.parse().unwrap()];
                stream.read_exact(&mut body).await.unwrap();
                request.push_str(std::str::from_utf8(&body).unwrap());
            }
            tx.send(request).unwrap();
            let Some(response) = replies.next() else {
                return;
            };
            stream.write_all(response.as_bytes()).await.unwrap();
        }
    });
    (site, rx)
}

pub(crate) fn response(status: u16, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

pub(crate) fn redirect(target: &str) -> String {
    format!(
        "HTTP/1.1 302 Found\r\nLocation: {target}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    )
}

pub(crate) fn check_requests(requests: mpsc::UnboundedReceiver<String>, paths: &[&str]) {
    check_with_slots(requests, paths, &[]);
}

pub(crate) fn check_with_slots(
    mut requests: mpsc::UnboundedReceiver<String>,
    paths: &[&str],
    slots: &[&str],
) {
    assert_eq!(requests.len(), paths.len() + slots.len());
    let mut next = || {
        let request = requests.try_recv().unwrap();
        let ua = request
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(key, _)| key.eq_ignore_ascii_case("User-Agent"))
            .unwrap()
            .1;
        assert_eq!(
            ua,
            format!("butai/{} (+https://github.com/Zagzuz/butai)", crate::consts::VERSION)
        );
        assert!(!request.to_ascii_lowercase().contains("\r\ncookie:"));
        assert!(!request.to_ascii_lowercase().contains("\r\nauthorization:"));
        request
    };
    for path in paths {
        assert!(next().starts_with(&format!("GET {path} HTTP/1.1\r\n")));
    }
    for slot in slots {
        let request = next();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /wp/wp-admin/admin-ajax.php HTTP/1.1\r\n"));
        assert!(head.lines().any(|line| {
            line.eq_ignore_ascii_case("Content-Type: application/x-www-form-urlencoded")
        }));
        assert_eq!(
            body,
            format!("action=child_search&array%5B%5D=&array%5B%5D=&array%5B%5D={slot}")
        );
    }
}
