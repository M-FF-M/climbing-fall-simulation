// Reuse the lossless column collector with the original F2 experiment envelope.
const columns = require('../codec/columns.cjs');
function collect(saved) {
  const table = columns.collect(saved);
  table.meta = {experiment: 'F2', ...table.meta};
  return table;
}
module.exports = {...columns, collect};
