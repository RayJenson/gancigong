/**
 * Tauri 桥接：把 GanciApi 映射到 Rust 侧的 invoke 命令与事件。
 * 仅在 Tauri 环境且尚无可用的 window.ganci 时加载。
 */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type {
  AiModel,
  AiProvider,
  ContextGroup,
  ContextImportInspect,
  ContextImportSummary,
  ContextExportSummary,
  ContextMaterial,
  ContextScope,
  ContextGlossReply,
  ContextTranslation,
  ContextSourceType,
  CsvPick,
  DashboardState,
  DelayResult,
  DictHit,
  ExportResult,
  FlowStatus,
  FloatBallAppearance,
  GanciApi,
  ImportResult,
  LearnEntry,
  LearnFinish,
  LearnOrder,
  LearnRound,
  ListInfo,
  LookupHit,
  ParsedSubtitle,
  Rating,
  ReviewSkin,
  RoundPlan,
  Settings,
  SettingsBundle,
  StatsOverview,
  ThemeState,
  TtsClip,
  TtsVoice,
  UnitInfo,
  UpdateInfo,
  UpsertResult,
  WordDetail,
  WordInput,
  WordQuery,
  WordRainLayout,
  WordRainState,
  WordRainStats,
  WordRainWord,
  WordRow,
  WrongBookCounts,
  WrongBookEntry,
  WrongWord,
} from '@shared/types'

function subscribe<T>(event: string, cb: (payload: T) => void): () => void {
  const pending = listen<T>(event, (e) => cb(e.payload))
  return () => {
    void pending.then((unlisten) => unlisten())
  }
}

const api: GanciApi = {
  settingsAll: () => invoke<SettingsBundle>('settings_all'),
  settingsSet: (patch: Partial<Settings>) => invoke<Settings>('settings_set', { patch }),

  ttsVoices: () => invoke<TtsVoice[]>('tts_voices'),
  ttsSpeak: (text: string, voice?: string | null) =>
    invoke<TtsClip>('tts_speak', { text, voice: voice ?? null }),

  themeState: () => invoke<ThemeState>('theme_state'),
  themeBackgroundPick: () => invoke<string | null>('theme_background_pick'),
  themeBackgroundClear: () => invoke<boolean>('theme_background_clear'),

  listsList: () => invoke<ListInfo[]>('lists_list'),
  listsCreate: (name: string, remark?: string) => invoke<number>('lists_create', { name, remark: remark ?? '' }),
  listsRename: (id: number, name: string, remark?: string) =>
    invoke<boolean>('lists_rename', { id, name, remark }),
  listsDelete: (id: number) => invoke<number>('lists_delete', { id }),
  listsResetProgress: (id: number) => invoke<number>('lists_reset_progress', { id }),
  listsSetOrder: (id: number, order: LearnOrder | null) =>
    invoke<boolean>('lists_set_order', { id, order }),

  unitsList: (listId?: number | null) => invoke<UnitInfo[]>('units_list', { listId: listId ?? null }),
  unitsCreate: (listId: number, name: string) => invoke<number>('units_create', { listId, name }),
  unitsRename: (id: number, name: string) => invoke<boolean>('units_rename', { id, name }),
  unitsDelete: (id: number) => invoke<number>('units_delete', { id }),

  wordsList: (query: WordQuery) => invoke<{ rows: WordRow[]; total: number }>('words_list', { query }),
  wordDetail: (wordId: number) => invoke<WordDetail | null>('word_detail', { wordId }),
  wordsCreate: (listId: number, input: WordInput) =>
    invoke<UpsertResult>('words_create', { listId, input }),
  wordsUpdate: (id: number, input: WordInput) => invoke<WordRow>('words_update', { id, input }),
  wordsDelete: (ids: number[]) => invoke<number>('words_delete', { ids }),
  wordsMove: (ids: number[], unitId: number | null) => invoke<number>('words_move', { ids, unitId }),
  wordsPickCsv: () => invoke<CsvPick | null>('words_pick_csv'),
  wordsImport: (path: string, listId: number | null, unitId?: number | null) =>
    invoke<ImportResult>('words_import', { path, listId, unitId: unitId ?? null }),
  wordsExport: (listId: number | null) => invoke<ExportResult | null>('words_export', { listId }),
  openDataDir: () => invoke<string>('open_data_dir'),
  updateCheck: () => invoke<UpdateInfo>('update_check'),
  openExternal: (url: string) => invoke<void>('open_external', { url }),
  dictLookup: (term: string) => invoke<LookupHit | null>('dict_lookup', { term }),
  dictSearch: (query: string, limit?: number) =>
    invoke<DictHit[]>('dict_search', { query, limit: limit ?? 8 }),

  dashboardState: () => invoke<DashboardState>('dashboard_state'),
  statsOverview: () => invoke<StatsOverview>('stats_overview'),
  flowStatus: () => invoke<FlowStatus>('flow_status'),

  reviewStartNow: (scope?: 'mixed' | 'new' | 'due') =>
    invoke<{ ok: boolean; reason?: string; roundId?: number }>('review_start_now', { scope: scope ?? null }),
  reviewPlan: (roundId: number) => invoke<RoundPlan | null>('review_plan', { roundId }),
  reviewRate: (roundId: number, wordId: number, rating: Rating) =>
    invoke<{ nextDueAt: number; intervalDays: number } | null>('review_rate', { roundId, wordId, rating }),
  reviewFinish: (roundId: number) => invoke<boolean>('review_finish', { roundId }),
  reviewDelay: (roundId: number, reason: string) => invoke<DelayResult>('review_delay', { roundId, reason }),
  reviewAbort: (roundId: number) => invoke<boolean>('review_abort', { roundId }),
  reviewSkin: (skin: ReviewSkin) => invoke<boolean>('review_skin', { skin }),

  learnPause: () => invoke<boolean>('learn_pause'),
  learnResume: () => invoke<boolean>('learn_resume'),
  learnStart: (scope?: 'new' | 'wrong', extra?: boolean) =>
    invoke<LearnRound>('learn_start', { scope: scope ?? null, extra: extra ?? false }),
  learnWrongList: () => invoke<WrongWord[]>('learn_wrong_list'),
  learnWrongMark: (wordId: number) => invoke<number>('learn_wrong_mark', { wordId }),
  learnFinish: (startedAt: number, entries: LearnEntry[], scope?: 'new' | 'wrong') =>
    invoke<LearnFinish>('learn_finish', { startedAt, entries, scope: scope ?? null }),

  learnProgressGet: (scope: 'new' | 'wrong') => invoke<string | null>('learn_progress_get', { scope }),
  learnProgressSave: (scope: 'new' | 'wrong', payload: string) =>
    invoke<boolean>('learn_progress_save', { scope, payload }),
  learnProgressClear: (scope: 'new' | 'wrong') => invoke<boolean>('learn_progress_clear', { scope }),

  wrongsList: (scope: 'today' | 'all') => invoke<WrongBookEntry[]>('wrongs_list', { scope }),
  wrongsCounts: () => invoke<WrongBookCounts>('wrongs_counts'),
  wrongsRemove: (wordIds: number[]) => invoke<number>('wrongs_remove', { wordIds }),

  kioskStatus: () => invoke<{ engaged: boolean; pid: number | null }>('kiosk_status'),

  floatMenuToggle: () => invoke<void>('float_menu_toggle'),
  floatMenuClose: () => invoke<void>('float_menu_close'),
  floatBallState: () => invoke<FloatBallAppearance>('float_ball_state'),
  floatBallImagePick: () => invoke<string | null>('float_ball_image_pick'),
  floatBallImageSave: (data: string) => invoke<string>('float_ball_image_save', { data }),
  floatBallImageClear: () => invoke<boolean>('float_ball_image_clear'),
  onFloatBallAppearance: (cb: (p: FloatBallAppearance) => void) =>
    subscribe<FloatBallAppearance>('floatball:appearance', cb),
  openMain: (path?: string) => invoke<void>('open_main', { path: path ?? null }),

  wordrainPick: (count: number, exclude: number[]) =>
    invoke<WordRainWord[]>('wordrain_pick', { count, exclude }),
  wordrainLayout: () => invoke<WordRainLayout>('wordrain_layout'),
  wordrainStats: () => invoke<WordRainStats>('wordrain_stats'),
  wordrainState: () => invoke<WordRainState>('wordrain_state'),
  wordrainSnooze: (minutes: number) => invoke<void>('wordrain_snooze', { minutes }),
  wordrainClickable: (on: boolean) => invoke<void>('wordrain_clickable', { on }),
  onWordRainFullscreen: (cb: (p: { fullscreen: boolean }) => void) =>
    subscribe<{ fullscreen: boolean }>('wordrain:fullscreen', cb),
  onWordRainSnooze: (cb: (p: { until: number }) => void) =>
    subscribe<{ until: number }>('wordrain:snooze', cb),
  onWordRainCursor: (cb: (pos: { x: number; y: number }) => void) =>
    subscribe<{ x: number; y: number }>('wordrain:cursor', cb),

  aiProvidersList: () => invoke<AiProvider[]>('ai_providers_list'),
  aiProviderSave: (provider: AiProvider) =>
    invoke<AiProvider>('ai_provider_save', {
      id: provider.id,
      name: provider.name,
      baseUrl: provider.baseUrl,
      apiKey: provider.apiKey,
    }),
  aiProviderDelete: (id: number) => invoke<boolean>('ai_provider_delete', { id }),
  aiModelsList: () => invoke<AiModel[]>('ai_models_list'),
  aiModelsSet: (providerId: number, models: string[]) =>
    invoke<AiModel[]>('ai_models_set', { providerId, models }),
  aiFetchModels: (baseUrl: string, apiKey: string) =>
    invoke<string[]>('ai_fetch_models', { baseUrl, apiKey }),
  aiModelTest: (id: number) => invoke<string>('ai_model_test', { id }),

  contextGroupsList: () => invoke<ContextGroup[]>('context_groups_list'),
  contextGroupCreate: (title: string, description: string, cover: string | null) =>
    invoke<ContextGroup>('context_group_create', { title, description, cover }),
  contextGroupUpdate: (
    id: number,
    title: string | null,
    description: string | null,
    cover: string | null
  ) => invoke<ContextGroup>('context_group_update', { id, title, description, cover }),
  contextGroupDelete: (id: number) => invoke<number>('context_group_delete', { id }),
  contextGroupOpen: (id: number) => invoke<boolean>('context_group_open', { id }),
  contextGroupSetLast: (id: number, materialId: number) =>
    invoke<boolean>('context_group_set_last', { id, materialId }),
  contextPickCover: () => invoke<CsvPick | null>('context_pick_cover'),
  contextSaveThumbnail: (materialId: number, data: string) =>
    invoke<string>('context_save_thumbnail', { id: materialId, data }),
  contextScreenshotSave: (data: string) => invoke<string>('context_screenshot_save', { data }),
  contextRevealFile: (path: string) => invoke<void>('context_reveal_file', { path }),
  contextExportPick: () => invoke<string | null>('context_export_pick'),
  contextExportZip: (dest: string, groupIds?: number[]) =>
    invoke<ContextExportSummary>('context_export_zip', { dest, groupIds: groupIds ?? null }),
  contextImportPick: () => invoke<string | null>('context_import_pick'),
  contextImportInspect: (zipPath: string, destDir?: string | null) =>
    invoke<ContextImportInspect>('context_import_inspect', { zipPath, destDir: destDir ?? null }),
  contextImportZip: (zipPath: string, destDir: string) =>
    invoke<ContextImportSummary>('context_import_zip', { zipPath, destDir }),
  contextPickFolder: (defaultDir: string) =>
    invoke<string | null>('context_pick_folder', { default: defaultDir }),
  contextMediaUrl: (rel: string) => invoke<string>('context_media_url', { rel }),

  contextMaterialsList: (groupId?: number | null) =>
    invoke<ContextMaterial[]>('context_materials_list', { groupId: groupId ?? null }),
  contextPickSubtitle: () => invoke<CsvPick | null>('context_pick_subtitle'),
  contextPickVideo: () => invoke<CsvPick | null>('context_pick_video'),
  contextMaterialCreate: (
    groupId: number | null,
    title: string,
    sourceType: ContextSourceType,
    source: string,
    subtitlePath: string | null,
    cover?: string | null
  ) =>
    invoke<ContextMaterial>('context_material_create', {
      groupId,
      title,
      sourceType,
      source,
      subtitlePath,
      cover: cover ?? null,
    }),
  contextMaterialUpdate: (id: number, title: string | null, cover: string | null) =>
    invoke<ContextMaterial>('context_material_update', { id, title, cover }),
  contextMaterialTouch: (id: number) => invoke<boolean>('context_material_touch', { id }),
  contextMaterialDelay: (id: number, delayMs: number) =>
    invoke<number>('context_material_delay', { id, delayMs }),
  contextMaterialDelete: (id: number) => invoke<boolean>('context_material_delete', { id }),
  contextMarksList: (materialId: number) => invoke<string[]>('context_marks_list', { materialId }),
  contextMarkToggle: (materialId: number, term: string) =>
    invoke<boolean>('context_mark_toggle', { materialId, term }),
  contextParseSubtitle: (path: string, scope?: ContextScope) =>
    invoke<ParsedSubtitle>('context_parse_subtitle', { path, scope: scope ?? null }),
  contextProxyBase: () => invoke<string>('context_proxy_base'),
  contextTranslate: (texts: string[]) => invoke<ContextTranslation>('context_translate', { texts }),
  contextGloss: (sentences: string[], words: string[][]) =>
    invoke<ContextGlossReply>('context_gloss', { sentences, words }),

  onDataChanged: (cb: () => void) => subscribe<void>('data:changed', () => cb()),
  onNavigate: (cb: (path: string) => void) => subscribe<string>('app:navigate', cb),
  onScheduleChanged: (cb: (status: FlowStatus) => void) => subscribe<FlowStatus>('schedule:changed', cb),
  onDelayDenied: (cb: (payload: { roundId: number; used: number; quota: number }) => void) =>
    subscribe<{ roundId: number; used: number; quota: number }>('review:delay-denied', cb),
}

if (!window.ganci) window.ganci = api
