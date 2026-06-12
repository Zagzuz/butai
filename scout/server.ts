import {createServer, type Server} from 'nice-grpc';
import {type ButaiScoutServiceImplementation, ButaiScoutDefinition, ScrapeError, ScrapeRequest, ScrapeResponse} from './compiled_proto/scout';
import {sites} from './sites';

const scoutPort = process.env.BUTAI_SCOUT_PORT ?? '50051';

const impl: ButaiScoutServiceImplementation = {
    async scraping(request: ScrapeRequest): Promise<ScrapeResponse> {
        const handler = sites[request.site];

        if (!handler) {
            return {
                unsupported: {}
            };
        }

        try {
            const data = await handler.scrape();
            return {
                success: {}
            };
        } catch (err) {
            return {
                error: ScrapeError.ParseFailure
            };
        }
    }
};

const server = createServer();
server.add(ButaiScoutDefinition, impl);

async function waitForShutdown(server: Server) {
    await new Promise<void>(resolve => {
        process.on('SIGTERM', resolve);
        process.on('SIGINT', resolve);
    });
    console.log("Server got shutdown signal");
    await server.shutdown();
}

await server.listen(`0.0.0.0:${scoutPort}`);
console.log(`Server is listening on ${scoutPort}`);
await waitForShutdown(server);
