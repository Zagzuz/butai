use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(any(feature = "scout-client", feature = "scout-server"))]
    {
        tonic_prost_build::configure()
            .build_client(cfg!(feature = "scout-client"))
            .build_server(cfg!(feature = "scout-server"))
            .compile_protos(&["protobufs/scout.proto"], &["protobufs/"])?;
    }

    Ok(())
}
