import {Site} from '../compiled_proto/scout';
import * as hanjotei from './hanjotei.ts';

export const sites: Partial<Record<Site, { scrape: () => Promise<unknown> }>> = {
    [Site.Hanjotei]: hanjotei,
};
