// PH5: every call the page makes to the Mac; a failure is shown, never swallowed.

const SLOW_MS = 5000;

const START_MS = 30000;

const SIGNED_OUT = "This phone is signed out. On your Mac, open roundup › Settings › Phone, choose Add a phone, then scan the new code.";

export function createApi({ fetch, model, show, hide, signedOut, sent }) {
  async function call(path, body) {
    const abort = new AbortController();
    const limit = path === "/api/start" ? START_MS : SLOW_MS;
    const timer = setTimeout(() => abort.abort(), limit);

    try {
      const response = await fetch(path, {
        method: body === undefined ? "GET" : "POST",
        credentials: "same-origin",
        headers: body === undefined ? {} : { "content-type": "application/json" },
        body: body === undefined ? undefined : JSON.stringify(body),
        signal: abort.signal,
      });

      if (!response.ok) throw Object.assign(new Error(`${path} failed with ${response.status}`), { status: response.status });

      hide();

      return response.status === 204 ? null : response.json();
    } catch (error) {
      if (abort.signal.aborted) throw new Error(`${path} took over ${limit / 1000} s`);

      throw error.status ? error : new Error(`${path} failed: ${error.message}`);
    } finally {
      clearTimeout(timer);
    }
  }

  /** A 401 ends the session: the page says so; any other failure shows its cause. */
  function fail(error) {
    if (error.status === 401) {
      model.signedOut();
      signedOut();
    } else {
      show(`Not done: ${error.message}`);
    }
  }

  return {
    call,
    fail,
    send: (path, body) =>
      call(path, body)
        .then(() => sent())
        .catch(fail),
  };
}

export { SIGNED_OUT };
