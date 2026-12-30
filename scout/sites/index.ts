import {Site, type ScrapeRequest} from '../compiled_proto/scout';
import * as hanjotei from './hanjotei.ts';

export const sites: Partial<Record<Site, { scrape: (request: ScrapeRequest) => Promise<void> }>> = {
    [Site.Hanjotei]: hanjotei,
};
