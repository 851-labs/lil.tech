import { fileURLToPath } from "node:url";
import * as Alchemy from "alchemy";
import * as Cloudflare from "alchemy/Cloudflare";
import { Effect } from "effect";

const domains: Partial<Record<string, string>> = {
  staging: "staging.lil.tech",
  prod: "lil.tech",
};

// Keep the existing stack and Worker names so both domains update in place.
export default Alchemy.Stack(
  "lil-site",
  { providers: Cloudflare.providers(), state: Cloudflare.state() },
  Effect.gen(function* () {
    const stage = yield* Alchemy.Stage;
    const site = yield* Cloudflare.Worker("Site", {
      domain: domains[stage],
      assets: {
        directory: fileURLToPath(new URL("./public", import.meta.url)),
        htmlHandling: "drop-trailing-slash",
        notFoundHandling: "none",
      },
    });
    return { url: site.url };
  }),
);
