import type {
  BackendClient,
  CadAttributeEdit,
  CadAttributeList,
  ChangeResult,
  CornerMove,
  Criterion,
  ErrorMessage,
  ModelCommit,
  NewWall,
  ObjectParameter,
  ObjectTransform,
  ParameterDefinition,
  ParameterSetting,
  ProjectSettings,
  ProjectState,
  RecentProject,
  Result,
  StoreyEntry,
  WallAdjust,
  WallChain,
  WallCurve,
  WallSplit,
  WallTrim,
} from "./BackendClient";
import { commands, type AiAccess, type ComponentEntry } from "./bindings";
import { events, type AiOrder, type AiOrderAttachments, type AiOrderEnded } from "./bindings";
import type { AiAccount, AiKeyCheck } from "./bindings";
import type { AiDecision, AiOpenSet } from "./bindings";
import type { AiChatRecord, AiProviderInfo } from "./bindings";
import type { AiLockAnswer } from "./bindings";
import type { AiPriceList, AiUsage } from "./bindings";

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

  parameterList(tool: string): Promise<Result<ParameterDefinition[], ErrorMessage>> {
    return commands.parameterList(tool);
  }

  objectParameters(entityIds: string[]): Promise<Result<ObjectParameter[], ErrorMessage>> {
    return commands.objectParameters(entityIds);
  }

  changeObjectParameters(
    entityIds: string[],
    settings: ParameterSetting[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeObjectParameters(entityIds, settings);
  }

  projectSettings(): Promise<Result<ProjectSettings, ErrorMessage>> {
    return commands.projectSettings();
  }

  changeProjectSettings(settings: ParameterSetting[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeProjectSettings(settings);
  }

  toolPresets(tool: string): Promise<Result<ParameterSetting[], ErrorMessage>> {
    return commands.toolPresets(tool);
  }

  saveToolPresets(tool: string, settings: ParameterSetting[]): Promise<Result<null, ErrorMessage>> {
    return commands.saveToolPresets(tool, settings);
  }

  hasSavedToolPresets(tool: string): Promise<Result<boolean, ErrorMessage>> {
    return commands.hasSavedToolPresets(tool);
  }

  cadAttributes(): Promise<Result<CadAttributeList[], ErrorMessage>> {
    return commands.cadAttributes();
  }

  changeCadAttributes(
    edits: CadAttributeEdit[],
    stepName?: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeCadAttributes(edits, stepName ?? null);
  }

  undo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.undo();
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

  selectByCriteria(
    criteria: Criterion[],
    storey: string | null,
  ): Promise<Result<string[], ErrorMessage>> {
    return commands.selectByCriteria(criteria, storey);
  }

  transformObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.transformObjects(transform);
  }

  offsetWall(wallId: string, distance: number): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.offsetWall(wallId, distance);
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

  moveToStoreys(
    entityIds: string[],
    storeys: string[],
    copy: boolean,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.moveToStoreys(entityIds, storeys, copy);
  }

  sprayToolPresets(entityId: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.sprayToolPresets(entityId);
  }

  createWalls(walls: NewWall[], chain: WallChain): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.createWalls(walls, chain);
  }

  trimWall(wallTrim: WallTrim): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.trimWall(wallTrim);
  }

  splitObjects(
    entityIds: string[],
    line: [[number, number], [number, number]],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.splitObjects(entityIds, line);
  }

  curveWall(wallCurve: WallCurve): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.curveWall(wallCurve);
  }

  adjustWalls(wallAdjust: WallAdjust): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.adjustWalls(wallAdjust);
  }

  multiplyObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.multiplyObjects(transform);
  }

  choosePlanPenSet(
    storeyId: string,
    penSetId: string | null,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    return commands.choosePlanPenSet(storeyId, penSetId);
  }

  // KI (M10)

  componentList(): Promise<Result<ComponentEntry[], ErrorMessage>> {
    return commands.componentList();
  }

  sendAiOrder(order: AiOrder, attachments?: AiOrderAttachments): Promise<number> {
    return commands.sendAiOrder(order, attachments ?? { files: [], links: [] });
  }

  cancelAiOrder(orderId: number): Promise<void> {
    return commands.cancelAiOrder(orderId);
  }

  onAiOrderEnded(listener: (ended: AiOrderEnded) => void): () => void {
    const listening = events.aiOrderEnded.listen((event) => listener(event.payload));
    return () => void listening.then((stop) => stop());
  }

  changeAiAccess(
    entityIds: string[],
    access: AiAccess,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.changeAiAccess(entityIds, access);
  }

  aiAccounts(): Promise<Result<AiAccount[], ErrorMessage>> {
    return commands.aiAccounts();
  }

  setAiKey(provider: string, key: string): Promise<Result<AiAccount, ErrorMessage>> {
    return commands.setAiKey(provider, key);
  }

  removeAiKey(provider: string): Promise<Result<AiAccount, ErrorMessage>> {
    return commands.removeAiKey(provider);
  }

  checkAiKey(provider: string): Promise<AiKeyCheck> {
    return commands.checkAiKey(provider);
  }

  aiOpenSet(): Promise<AiOpenSet | null> {
    return commands.aiOpenSet();
  }

  decideAiEntries(
    numbers: number[],
    decision: AiDecision,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.decideAiEntries(numbers, decision);
  }

  aiProviders(): Promise<AiProviderInfo[]> {
    return commands.aiProviders();
  }

  setDefaultModel(
    provider: string,
    model: string | null,
  ): Promise<Result<AiProviderInfo, ErrorMessage>> {
    return commands.setDefaultModel(provider, model);
  }

  aiChat(): Promise<Result<AiChatRecord, ErrorMessage>> {
    return commands.aiChat();
  }

  saveAiChat(chat: AiChatRecord): Promise<Result<null, ErrorMessage>> {
    return commands.saveAiChat(chat);
  }

  setAiServer(provider: string, address: string, model: string): Promise<Result<AiAccount, ErrorMessage>> {
    return commands.setAiServer(provider, address, model);
  }

  answerAiLock(
    number: number,
    answer: AiLockAnswer,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return commands.answerAiLock(number, answer);
  }

  aiUsage(): Promise<AiUsage> {
    return commands.aiUsage();
  }

  aiPrices(): Promise<AiPriceList> {
    return commands.aiPrices();
  }

  setAiPrice(
    model: string,
    input: number,
    output: number,
  ): Promise<Result<AiPriceList, ErrorMessage>> {
    return commands.setAiPrice(model, input, output);
  }

  resetAiPrices(): Promise<Result<AiPriceList, ErrorMessage>> {
    return commands.resetAiPrices();
  }
}
