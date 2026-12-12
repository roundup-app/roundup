import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, it } from "vitest";
import { createTauriApp } from "./tauri";
import { RpcError } from "./seam";

afterEach(clearMocks);

it("u52_the_native_adapter_reads_both_facts_without_a_project", async () => {
  const paths = ["/repos/one", "/repos/two"];
  const binary = { path: "/fake/claude", version: "3.2.1" };
  const commands: string[] = [];
  mockIPC(command => {
    commands.push(command);

    return command === "recent_projects" ? paths : binary;
  });
  const app = createTauriApp();
  expect(await app.recentProjects()).toEqual(paths);
  expect(await app.claudeBinary()).toEqual(binary);
  expect(commands).toEqual(["recent_projects", "claude_binary"]);
});

it("u52_the_native_adapter_refuses_malformed_facts", async () => {
  mockIPC(() => ({ path: 7, version: "wrong" }));
  const app = createTauriApp();
  await expect(app.recentProjects()).rejects.toBeInstanceOf(RpcError);
  await expect(app.claudeBinary()).rejects.toBeInstanceOf(RpcError);
});

it("u8334_the_native_adapter_reads_the_opencode_fact", async () => {
  const binary = { path: "/fake/opencode", version: "1.2.3" };
  const commands: string[] = [];
  mockIPC(command => {
    commands.push(command);

    return binary;
  });
  expect(await createTauriApp().opencodeBinary()).toEqual(binary);
  expect(commands).toEqual(["opencode_binary"]);
});

it("u8334_the_native_adapter_refuses_a_malformed_opencode_fact", async () => {
  mockIPC(() => ({ path: 7, version: "wrong" }));
  await expect(createTauriApp().opencodeBinary()).rejects.toBeInstanceOf(RpcError);
});

it("s6b_the_native_adapter_reads_gh_status_and_refuses_malformed_answers", async () => {
  mockIPC(() => ({ signedIn: true }));
  expect(await createTauriApp().ghStatus()).toEqual({ signedIn: true });
  mockIPC(() => null);
  expect(await createTauriApp().ghStatus()).toBeNull();
  mockIPC(() => ({ signedIn: "yes" }));
  await expect(createTauriApp().ghStatus()).rejects.toBeInstanceOf(RpcError);
});
