import type from data;
import source from data;
import defer from data;
import type from from data;
import {} from data with {};
import defaults, { read as fetch, type Row } from data;
import * as api from data;

export module data {
    'use strict';
    import { connect } from './db.js';
    export type Row = string;
    export let read = () => connect();
    export default read;
    module config {
        export { version } from './settings.js';
    }
    import { version } from config;
}

module nested.inner {
    export default 42;
}
module "literal name" {}
module "empty";
declare module ambient { module child {} }
declare module "external" {}
namespace Untouched { export const x = 1; }
