# Lessons

## Browser checks
- Clear test data with `localStorage.clear()` and a reload. Never call `indexedDB.deleteDatabase` while the app
  is open: the delete waits on the app's connection, and every later open of that database queues behind it
  until the browser restarts. (Since D4, SimDB closes on `versionchange` and gives up after 5 s, but the
  browser still needs a restart to clear a delete that is already stuck.)

## Balance
- A reward or suitability check that asks "does any hex fit?" is dominated by odd hexes (a wet corner, a
  less alkaline patch). Rank by how much of the site fits.
- A fixed threshold that applies to every species alike (poor soil) must not decide suitability: it rules out
  everything at once, and choice falls back to catalogue order.
