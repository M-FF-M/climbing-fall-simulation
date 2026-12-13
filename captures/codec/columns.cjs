// The F2 comparison uses the collector without the v1 envelope.
const columns = require('../../resources/capture-columns.js');
const {frameAt, checkOperation, orderAt} = require('../../resources/capture-fields.js');
module.exports = {...columns, frameAt, checkOperation, orderAt};
