#[cfg(any(feature = "scout-client", feature = "scout-server"))]
pub mod scout {
    crate::include_proto!("scout");
}
