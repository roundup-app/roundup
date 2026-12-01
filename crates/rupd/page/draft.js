// PH7: the Start sheet keeps its prompt until it is sent.

export function createDraft() {
  let prompt = "";
  let project = "";

  return {
    set(next) {
      prompt = next;
    },
    pick(next) {
      project = next;
    },
    prompt: () => prompt,
    project: () => project,
    async send(start) {
      if (!prompt.trim() || !project) return false;
      await start(project, prompt);
      prompt = "";

      return true;
    },
  };
}
