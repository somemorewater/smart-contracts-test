const anchor = require("@coral-xyz/anchor");

// Anchor runs this during `anchor deploy` / `anchor test`.
// For this beginner project, we don't need custom deploy logic.
module.exports = async function (provider) {
  anchor.setProvider(provider);
};

