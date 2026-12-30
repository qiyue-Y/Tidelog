import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  checkAppUpdate,
  downloadAndroidUpdate,
  getAppVersion,
  getUpdateProgress,
  installAndroidUpdate,
  openAndroidInstallPermission,
} from "./update";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("update api", () => {
  it("wraps Android update commands", async () => {
    await getAppVersion();
    expect(invokeMock).toHaveBeenCalledWith("get_app_version");
    await checkAppUpdate();
    expect(invokeMock).toHaveBeenCalledWith("check_app_update");
    await downloadAndroidUpdate();
    expect(invokeMock).toHaveBeenCalledWith("download_android_update");
    await getUpdateProgress();
    expect(invokeMock).toHaveBeenCalledWith("get_update_progress");
    await installAndroidUpdate();
    expect(invokeMock).toHaveBeenCalledWith("install_android_update");
    await openAndroidInstallPermission();
    expect(invokeMock).toHaveBeenCalledWith("open_android_install_permission");
  });
});
