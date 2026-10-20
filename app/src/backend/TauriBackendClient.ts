import type {
  BackendClient,
  ChangeResult,
  CornerMove,
  ErrorMessage,
  ModelCommit,
  NewWall,
  ProjectState,
  RecentProject,
  Result,
  StoreyEntry,
  WallSplit,
} from "./BackendClient";
import { commands } from "./bindings";

/**
 * {@link BackendClient} of the desktop app: calls the commands of the Rust side through
 * Tauri's IPC, using the generated bindings.
 */
export class TauriBackendClient implements BackendClient {
  recentProjects(): Promise<RecentProject[]> {
    return commands.recentProjects();
  }

  pickFolder(title: string): Promise<string | null> {
    return commands.pickFolder(title);
  }

  createProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    return commands.createProject(folder);
  }

  openProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    return commands.openProject(folder);
  }

  closeProject(): Promise<void> {
    return commands.closeProject();
  }

  projectState(): Promise<Result<ProjectState, ErrorMessage>> {
    return commands.projectState();
  }

  createWall(wall: NewWall): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.createWall(wall);
  }

  moveObjects(
    entityIds: string[],
    offset: [number, number],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.moveObjects(entityIds, offset);
  }

  moveCorner(cornerMove: CornerMove): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.moveCorner(cornerMove);
  }

  splitWall(wallSplit: WallSplit): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.splitWall(wallSplit);
  }

  changeThickness(wallId: string, thickness: number): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeThickness(wallId, thickness);
  }

  changeHeight(wallId: string, height: number): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeHeight(wallId, height);
  }

  undo(count = 1): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.undo(count);
  }

  redo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.redo();
  }

  deleteObjects(entityIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.deleteObjects(entityIds);
  }

  switchReferenceSides(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.switchReferenceSides(wallIds);
  }

  joinCorners(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.joinCorners(wallIds);
  }

  modelCommit(message: string): Promise<Result<ModelCommit, ErrorMessage>> {
    return commands.modelCommit(message);
  }

  changeStoreys(storeys: StoreyEntry[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeStoreys(storeys);
  }
}
