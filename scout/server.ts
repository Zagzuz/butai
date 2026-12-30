import {createServer, type Server} from 'nice-grpc';
import {ButaiScoutDefinition, ScrapeError, type ScrapeRequest, type ScrapeResponse} from './compiled_proto/scout';
import {sites} from './sites';
import {render} from './sites/yoshimoto';

export async function scraping(request: ScrapeRequest): Promise<ScrapeResponse> {
    const handler = sites[request.site];
    if (!handler) {
        return {unsupported: {}};
    }
    try {
        await handler.scrape(request);
        return {success: {}};
    } catch {
        return {error: ScrapeError.ParseFailure};
    }
}

async function waitForShutdown(server: Server) {
    await new Promise<void>(resolve => {
        process.on('SIGTERM', resolve);
        process.on('SIGINT', resolve);
    });
    console.log("Server got shutdown signal");
    await server.shutdown();
}

if (import.meta.main) {
    const server = createServer();
    server.add(ButaiScoutDefinition, {scraping, render});
    const address = `127.0.0.1:${process.env.BUTAI_SCOUT_PORT ?? '50051'}`;
    await server.listen(address);
    console.log(`Server is listening on ${address}`);
    await waitForShutdown(server);
}
