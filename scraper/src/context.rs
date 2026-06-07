#[derive(Clone)]
pub struct ScraperContext {
    #[cfg(feature = "html")]
    pub browser: std::sync::Arc<chromiumoxide::Browser>,
    #[cfg(feature = "grpc")]
    pub scout: butai_protocol::protos::scout::butai_scout_client::ButaiScoutClient<
        tonic::transport::Channel,
    >,
}
