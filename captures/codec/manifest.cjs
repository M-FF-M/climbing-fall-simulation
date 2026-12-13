// Reference codec entry points for the shared replay dictionary.
const manifest = require('../../resources/capture-manifest.js');
const {describeChannels} = require('../../resources/capture-columns.js');
module.exports = {...manifest, describeChannels};
