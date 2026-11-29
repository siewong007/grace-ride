import { FormEvent, useCallback, useEffect, useRef, useState } from 'react';
import { useLocation, useNavigate, useParams } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Eye,
  Play,
  Plus,
  Trash2,
} from 'lucide-react';
import { del, post, put, useApi } from '../api';
import GuideSteps from '../components/GuideSteps';
import { useGuideRunner } from '../components/GuideRunner';
import PhotoAttach from '../components/PhotoAttach';
import type { GuideDetailData, GuideStep } from '../types/help';
import {
  Button,
  Card,
  CardSkeleton,
  ErrorBox,
  Field,
  Modal,
  Page,
  PageHeader,
  useAction,
  useConfirm,
  useToast,
} from '../components/ui';

/** Pages a guide step can open; labels come from the navigation so they match what people see. */
const APP_PAGES: { key: string; value: string }[] = [
  { key: '', value: '' },
  { key: 'home', value: '/' },
  { key: 'myRides', value: '/rides' },
  { key: 'newRide', value: '/rides/new' },
  { key: 'drive', value: '/drive' },
  { key: 'events', value: '/events' },
  { key: 'myCosts', value: '/costs' },
  { key: 'settlements', value: '/settlements' },
  { key: 'reimbursements', value: '/reimbursements' },
  { key: 'myReport', value: '/report' },
  { key: 'help', value: '/help' },
  { key: 'profile', value: '/me' },
  { key: 'dashboard', value: '/admin' },
  { key: 'adminRides', value: '/admin/rides' },
  { key: 'liveMap', value: '/admin/live' },
  { key: 'announcements', value: '/admin/announcements' },
  { key: 'reimbReview', value: '/admin/reimbursements' },
  { key: 'reports', value: '/admin/reports' },
  { key: 'members', value: '/admin/members' },
  { key: 'roles', value: '/admin/roles' },
  { key: 'settings', value: '/admin/settings' },
  { key: 'audit', value: '/admin/audit' },
  // Item pages: `*` stands for whichever ride/event the person has open.
  { key: 'guideRidePage', value: '/rides/*' },
  { key: 'guideEventPage', value: '/events/*' },
  { key: 'guideEventSettle', value: '/events/*/settle' },
  { key: 'guideClaimPage', value: '/reimbursements/*' },
  { key: 'guidePlanBoard', value: '/admin/events/*/plan' },
];

const newStepId = () => `s_${Math.random().toString(36).slice(2, 10)}`;

const emptyStep = (): GuideStep => ({
  id: newStepId(),
  title_en: '',
  title_zh: '',
  body_en: '',
  body_zh: '',
  link: '',
  image_file_id: null,
});

type EditorForm = {
  slug: string;
  title_en: string;
  title_zh: string;
  summary_en: string;
  summary_zh: string;
  published: boolean;
  audience: 'member' | 'staff';
  steps: GuideStep[];
  sort_order: number;
};

interface EditorDraft {
  f: EditorForm;
  formLang: 'en' | 'zh';
  previewLang: 'en' | 'zh';
  autoSlug: boolean;
  isDuplicated: boolean;
  isDirty: boolean;
  customLinks: number[];
}

function slugify(text: string): string {
  return text
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/(^-|-$)/g, '');
}

export default function HelpGuideEditor() {
  const { t } = useTranslation('help');
  const { t: tc } = useTranslation();
  const { t: tl } = useTranslation('layout');
  const { slug } = useParams();
  const location = useLocation();
  const nav = useNavigate();
  const toast = useToast();
  const confirm = useConfirm();
  const { startWalkthrough } = useGuideRunner();
  const { busy, error, run } = useAction();

  const isNew = !slug;
  const draftKey = `graceride_help_editor_draft:${slug ?? 'new'}`;
  const clearEditorDraft = useCallback(() => {
    try {
      sessionStorage.removeItem(draftKey);
    } catch {
      // session storage is optional outside normal browser contexts
    }
  }, [draftKey]);
  const [restoredDraft] = useState<EditorDraft | null>(() => {
    try {
      const raw = sessionStorage.getItem(draftKey);
      return raw ? JSON.parse(raw) as EditorDraft : null;
    } catch {
      return null;
    }
  });
  const draftRestored = useRef(Boolean(restoredDraft));
  const { data: initialGuide, loading } = useApi<GuideDetailData>(
    slug ? `/help/guides/${slug}` : null,
  );

  const [formLang, setFormLang] = useState<'en' | 'zh'>(restoredDraft?.formLang ?? 'en');
  const [previewLang, setPreviewLang] = useState<'en' | 'zh'>(restoredDraft?.previewLang ?? 'en');

  const [f, setF] = useState<EditorForm>(restoredDraft?.f ?? {
    slug: '',
    title_en: '',
    title_zh: '',
    summary_en: '',
    summary_zh: '',
    published: false,
    audience: 'member' as 'member' | 'staff',
    steps: [emptyStep()],
    sort_order: 0,
  });

  const [autoSlug, setAutoSlug] = useState(restoredDraft?.autoSlug ?? isNew);
  const [isDuplicated, setIsDuplicated] = useState(restoredDraft?.isDuplicated ?? false);
  const [isDirty, setIsDirty] = useState(restoredDraft?.isDirty ?? false);
  const [checklistOpen, setChecklistOpen] = useState(false);
  // Steps whose link is being typed by hand ("Custom path…" chosen in the picker).
  const [customLinks, setCustomLinks] = useState<Set<number>>(new Set(restoredDraft?.customLinks ?? []));
  const setCustom = (idx: number, on: boolean) =>
    setCustomLinks((prev) => {
      const next = new Set(prev);
      if (on) next.add(idx);
      else next.delete(idx);
      return next;
    });

  // Populate from fetched guide
  useEffect(() => {
    if (initialGuide) {
      if (draftRestored.current) {
        draftRestored.current = false;
        clearEditorDraft();
        return;
      }
      setIsDuplicated(false);
      setF({
        slug: initialGuide.slug,
        title_en: initialGuide.title_en,
        title_zh: initialGuide.title_zh,
        summary_en: initialGuide.summary_en,
        summary_zh: initialGuide.summary_zh,
        published: initialGuide.published,
        audience: initialGuide.audience,
        steps: initialGuide.steps?.length
          ? initialGuide.steps.map((s) => ({ ...s, id: s.id || newStepId() }))
          : [emptyStep()],
        sort_order: (initialGuide as { sort_order?: number }).sort_order ?? 0,
      });
      setAutoSlug(false);
    }
  }, [clearEditorDraft, initialGuide, draftKey]);

  useEffect(() => {
    if (restoredDraft) clearEditorDraft();
  }, [clearEditorDraft, restoredDraft]);

  // Unsaved changes warning
  useEffect(() => {
    const handleBeforeUnload = (e: BeforeUnloadEvent) => {
      if (isDirty) {
        e.preventDefault();
        e.returnValue = '';
      }
    };
    window.addEventListener('beforeunload', handleBeforeUnload);
    return () => window.removeEventListener('beforeunload', handleBeforeUnload);
  }, [isDirty]);

  if (!isNew && loading && !initialGuide) {
    return (
      <Page width="wide">
        <CardSkeleton count={3} />
      </Page>
    );
  }

  const handleTitleEnChange = (val: string) => {
    setIsDirty(true);
    setF((prev) => {
      const nextSlug = autoSlug ? slugify(val) : prev.slug;
      return { ...prev, title_en: val, slug: nextSlug };
    });
  };

  const setStep = (idx: number, patch: Partial<GuideStep>) => {
    setIsDirty(true);
    setF((prev) => ({
      ...prev,
      steps: prev.steps.map((s, j) => (j === idx ? { ...s, ...patch } : s)),
    }));
  };

  const moveStep = (idx: number, delta: -1 | 1) => {
    setCustomLinks(new Set());
    setIsDirty(true);
    setF((prev) => {
      const steps = [...prev.steps];
      const [item] = steps.splice(idx, 1);
      steps.splice(idx + delta, 0, item);
      return { ...prev, steps };
    });
  };

  const removeStep = (idx: number) => {
    setCustomLinks(new Set());
    setIsDirty(true);
    setF((prev) => ({
      ...prev,
      steps: prev.steps.filter((_, j) => j !== idx),
    }));
    toast(t('stepRemoved', 'Step removed'), 'info');
  };

  const addStep = () => {
    setIsDirty(true);
    setF((prev) => ({ ...prev, steps: [...prev.steps, emptyStep()] }));
  };

  // Checklist validation
  const validSlug = /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(f.slug);
  const isInvalidStepLink = (link: string) =>
    Boolean(link) &&
    (!link.startsWith('/') || link.startsWith('//') || link.startsWith('/api/') || link.includes(':'));
  const invalidStepLink = f.steps.some((s) => isInvalidStepLink(s.link));
  const missingEn = !f.title_en.trim() || !f.summary_en.trim() || f.steps.some((s) => !s.title_en.trim());
  const missingZh = !f.title_zh.trim() || !f.summary_zh.trim() || f.steps.some((s) => !s.title_zh.trim());
  const gaps: string[] = [];
  if (!validSlug) gaps.push('URL slug must contain lowercase letters, numbers, and hyphens only');
  if (!f.title_en.trim()) gaps.push('English title is missing');
  if (!f.title_zh.trim()) gaps.push('Chinese title is missing');
  if (!f.summary_en.trim()) gaps.push('English summary is missing');
  if (!f.summary_zh.trim()) gaps.push('Chinese summary is missing');
  f.steps.forEach((s, i) => {
    if (!s.title_en.trim()) gaps.push(`Step ${i + 1} English title is missing`);
    if (!s.title_zh.trim()) gaps.push(`Step ${i + 1} Chinese title is missing`);
    if (isInvalidStepLink(s.link)) gaps.push(`Step ${i + 1} link must be a valid in-app path starting with /`);
  });

  const saveGuide = async (shouldPublish?: boolean) => {
    if (!validSlug || invalidStepLink) {
      const msg = !validSlug
        ? 'URL slug must contain lowercase letters, numbers, and hyphens only'
        : 'Step links must be valid in-app paths starting with /';
      toast(msg, 'error');
      return;
    }
    const payload = {
      ...f,
      steps: f.steps.map((s) => ({ ...s, id: s.id || newStepId() })),
      published: shouldPublish !== undefined ? shouldPublish : f.published,
    };

    run(async () => {
      if (initialGuide && !isDuplicated) {
        await put(`/help/guides/${initialGuide.id}`, payload);
      } else {
        await post('/help/guides', payload);
      }
      setIsDuplicated(false);
      setIsDirty(false);
      clearEditorDraft();
      toast(t('guideSaved'));
      nav(`/help/guides/${payload.slug}`);
    });
  };

  const handlePublishClick = () => {
    if (gaps.length > 0) {
      setChecklistOpen(true);
    } else {
      saveGuide(true);
    }
  };

  const handleDelete = async () => {
    if (!initialGuide) return;
    const ok = await confirm({
      title: t('guideDelete'),
      body: t('guideDeleteConfirm'),
      confirmLabel: t('guideDelete'),
      tone: 'danger',
    });
    if (!ok) return;

    run(async () => {
      await del(`/help/guides/${initialGuide.id}`);
      toast(t('guideDeleted', 'Guide deleted'));
      nav('/help?tab=guides');
    });
  };

  const handleDuplicate = () => {
    const duplicatedSlug = `${f.slug}-copy`;
    setIsDuplicated(true);
    setAutoSlug(false);
    setF((prev) => ({
      ...prev,
      slug: duplicatedSlug,
      title_en: `${prev.title_en} (Copy)`,
      title_zh: `${prev.title_zh} (Copy)`,
      published: false,
      steps: prev.steps.map((s) => ({ ...s, id: newStepId() })),
    }));
    setIsDirty(true);
    toast(t('guideDuplicated', 'Duplicated as new draft'));
  };

  const testWalkthrough = () => {
    const draft: EditorDraft = {
      f,
      formLang,
      previewLang,
      autoSlug,
      isDuplicated,
      isDirty,
      customLinks: [...customLinks],
    };
    try {
      sessionStorage.setItem(draftKey, JSON.stringify(draft));
    } catch {
      toast(t('guideDraftCouldNotBeSavedForPreview', 'Could not preserve this draft for the preview.'), 'error');
      return;
    }
    startWalkthrough({
      id: initialGuide && !isDuplicated ? initialGuide.id : 0,
      slug: f.slug,
      title_en: f.title_en,
      title_zh: f.title_zh,
      summary_en: f.summary_en,
      summary_zh: f.summary_zh,
      published: f.published,
      audience: f.audience,
      steps: f.steps,
    }, 0, { preview: true, returnTo: `${location.pathname}${location.search}` });
  };

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    saveGuide();
  };

  return (
    <Page width="wide">
      <form onSubmit={handleSubmit} className="stack">
        <PageHeader
          title={isNew || isDuplicated ? t('guideNew') : t('guideEditPage')}
          back="/help?tab=guides"
          actions={
            <div className="btn-row nowrap align-center">
              <Button
                variant="ghost"
                size="sm"
                type="button"
                onClick={testWalkthrough}
                icon={<Play size={14} />}
              >
                {t('testWalkthrough', 'Test walkthrough')}
              </Button>
              {!isNew && !isDuplicated && (
                <Button
                  variant="ghost"
                  size="sm"
                  type="button"
                  onClick={handleDuplicate}
                  icon={<Copy size={14} />}
                >
                  {t('duplicate', 'Duplicate')}
                </Button>
              )}
              {!isNew && !isDuplicated && (
                <Button
                  variant="danger"
                  size="sm"
                  type="button"
                  onClick={handleDelete}
                  icon={<Trash2 size={14} />}
                >
                  {t('guideDelete')}
                </Button>
              )}
            </div>
          }
        />

        {/* Stage Save Bar */}
        <div className="card tight row between nowrap align-center" style={{ background: 'var(--surface-2)' }}>
          <div className="row nowrap gap-sm align-center">
            <span className="bold small">
              {f.published ? t('statusPublished', 'Stage: Published') : t('statusDraft', 'Stage: Draft')}
            </span>
            <label className="check" style={{ margin: 0 }}>
              <input
                type="checkbox"
                checked={f.published}
                onChange={(e) => {
                  setIsDirty(true);
                  setF({ ...f, published: e.target.checked });
                }}
              />
              <span>{t('guidePublishedLabel')}</span>
            </label>
          </div>
          <div className="btn-row nowrap">
            <Button variant="secondary" type="submit" loading={busy}>
              {t('saveDraft', 'Save draft')}
            </Button>
            {!f.published && (
              <Button
                variant="primary"
                type="button"
                onClick={handlePublishClick}
                disabled={busy}
              >
                {t('publish', 'Publish…')}
              </Button>
            )}
          </div>
        </div>

        <ErrorBox error={error} />

        {/* 2-column layout on wide screens: form left, live preview right */}
        <div className="grid cols-2" style={{ alignItems: 'start' }}>
          {/* Left Column: Form */}
          <div className="stack">
            {/* Basics */}
            <Card className="stack">
              <h3>{t('guideBasics', 'Basics')}</h3>

              <Field label={t('guideSlug')}>
                <input
                  className="input"
                  required
                  value={f.slug}
                  onChange={(e) => {
                    setIsDirty(true);
                    setAutoSlug(false);
                    setF({ ...f, slug: e.target.value.toLowerCase().replace(/[^a-z0-9-]/g, '') });
                  }}
                  onBlur={() => setF((prev) => ({ ...prev, slug: slugify(prev.slug) }))}
                />
              </Field>

              <div className="field">
                <span id="guide-audience-label">{t('guideAudience')}</span>
                <div className="segmented-control" role="group" aria-labelledby="guide-audience-label">
                  <button
                    type="button"
                    className={`segmented-item ${f.audience === 'member' ? 'active' : ''}`}
                    aria-pressed={f.audience === 'member'}
                    onClick={() => {
                      setIsDirty(true);
                      setF({ ...f, audience: 'member' });
                    }}
                  >
                    {t('audienceMembers')}
                  </button>
                  <button
                    type="button"
                    className={`segmented-item ${f.audience === 'staff' ? 'active' : ''}`}
                    aria-pressed={f.audience === 'staff'}
                    onClick={() => {
                      setIsDirty(true);
                      setF({ ...f, audience: 'staff' });
                    }}
                  >
                    {t('audienceStaff')}
                  </button>
                </div>
              </div>

              {/* Language Switch for Content Fields */}
              <div className="stack-xs" style={{ marginTop: 'var(--space-2)' }}>
                <div className="row between nowrap">
                  <span className="bold small">{t('contentLanguage', 'Content language')}</span>
                  <div className="segmented-control">
                    <button
                      type="button"
                      aria-pressed={formLang === 'en'}
                      className={`segmented-item ${formLang === 'en' ? 'active' : ''}`}
                      onClick={() => setFormLang('en')}
                    >
                      <span>{t('langEn')}</span>
                      {missingEn && <span className="dot" style={{ background: 'var(--danger)' }} />}
                    </button>
                    <button
                      type="button"
                      aria-pressed={formLang === 'zh'}
                      className={`segmented-item ${formLang === 'zh' ? 'active' : ''}`}
                      onClick={() => setFormLang('zh')}
                    >
                      <span>{t('langZh')}</span>
                      {missingZh && <span className="dot" style={{ background: 'var(--danger)' }} />}
                    </button>
                  </div>
                </div>

                {formLang === 'en' ? (
                  <>
                    <Field label={t('guideTitleEn')}>
                      <input
                        className="input"
                        required
                        value={f.title_en}
                        onChange={(e) => handleTitleEnChange(e.target.value)}
                        placeholder={t('titleEnPlaceholder')}
                      />
                    </Field>
                    <Field label={t('guideSummaryEn')}>
                      <textarea
                        className="input"
                        rows={2}
                        value={f.summary_en}
                        onChange={(e) => {
                          setIsDirty(true);
                          setF({ ...f, summary_en: e.target.value });
                        }}
                        placeholder={t('summaryEnPlaceholder')}
                      />
                    </Field>
                  </>
                ) : (
                  <>
                    <Field label={t('guideTitleZh')}>
                      <input
                        className="input"
                        value={f.title_zh}
                        onChange={(e) => {
                          setIsDirty(true);
                          setF({ ...f, title_zh: e.target.value });
                        }}
                        placeholder={t('titleZhPlaceholder')}
                      />
                    </Field>
                    <Field label={t('guideSummaryZh')}>
                      <textarea
                        className="input"
                        rows={2}
                        value={f.summary_zh}
                        onChange={(e) => {
                          setIsDirty(true);
                          setF({ ...f, summary_zh: e.target.value });
                        }}
                        placeholder={t('summaryZhPlaceholder')}
                      />
                    </Field>
                  </>
                )}
              </div>
            </Card>

            {/* Steps */}
            <Card className="stack">
              <div className="row between nowrap">
                <h3>{t('guideStepsTitle', 'Workflow Steps')} ({f.steps.length})</h3>
                <Button variant="secondary" size="sm" type="button" onClick={addStep} icon={<Plus size={14} />}>
                  {t('guideAddStep')}
                </Button>
              </div>

              <div className="stack">
                {f.steps.map((s, idx) => (
                  <div key={s.id || idx} className="card tight stack-xs" style={{ background: 'var(--surface-2)' }}>
                    <div className="row between nowrap">
                      <span className="bold small ellipsis">
                        {idx + 1}. {(formLang === 'en' ? s.title_en : s.title_zh) || t('untitledStep')}
                      </span>
                      <div className="row nowrap gap-xs">
                        <Button
                          variant="ghost"
                          size="sm"
                          type="button"
                          disabled={idx === 0}
                          onClick={() => moveStep(idx, -1)}
                          aria-label={t('guideMoveUp')}
                        >
                          <ArrowUp size={14} />
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          type="button"
                          disabled={idx === f.steps.length - 1}
                          onClick={() => moveStep(idx, 1)}
                          aria-label={t('guideMoveDown')}
                        >
                          <ArrowDown size={14} />
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          type="button"
                          disabled={f.steps.length === 1}
                          onClick={() => removeStep(idx)}
                          aria-label={t('guideRemoveStep')}
                        >
                          <Trash2 size={14} />
                        </Button>
                      </div>
                    </div>

                    {formLang === 'en' ? (
                      <>
                        <Field label={t('guideStepTitleEn')}>
                          <input
                            className="input"
                            value={s.title_en}
                            onChange={(e) => setStep(idx, { title_en: e.target.value })}
                            placeholder={t('stepTitleEnPlaceholder')}
                          />
                        </Field>
                        <Field as="div" label={t('guideStepBodyEn')}>
                          <div className="stack-xs">
                            <div className="chips">
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_en: `${s.body_en}${s.body_en ? ' ' : ''}**bold**` })
                                }
                              >
                                {t('fmtBold')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_en: `${s.body_en}${s.body_en ? '\n' : ''}Note: ` })
                                }
                              >
                                {t('fmtNote')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_en: `${s.body_en}${s.body_en ? '\n' : ''}Tip: ` })
                                }
                              >
                                {t('fmtTip')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_en: `${s.body_en}${s.body_en ? '\n' : ''}Warning: ` })
                                }
                              >
                                {t('fmtWarning')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_en: `${s.body_en}${s.body_en ? ' ' : ''}\`code\`` })
                                }
                              >
                                {t('fmtCode')}
                              </button>
                            </div>
                            <textarea
                              className="input"
                              aria-label={t('guideStepBodyEn')}
                              rows={2}
                              value={s.body_en}
                              onChange={(e) => setStep(idx, { body_en: e.target.value })}
                              placeholder={t('stepBodyEnPlaceholder')}
                            />
                          </div>
                        </Field>
                        <div className="form-grid two">
                          <Field label={t('stepNoteKind')}>
                            <select
                              className="input"
                              value={s.note_kind ?? 'tip'}
                              onChange={(e) => setStep(idx, { note_kind: e.target.value as GuideStep['note_kind'] })}
                            >
                              <option value="tip">{t('noteKindTip')}</option>
                              <option value="note">{t('noteKindNote')}</option>
                              <option value="warning">{t('noteKindWarning')}</option>
                              <option value="important">{t('noteKindImportant')}</option>
                            </select>
                          </Field>
                          <Field label={t('stepNoteEn')}>
                            <input
                              className="input"
                              value={s.note_en ?? ''}
                              onChange={(e) => setStep(idx, { note_en: e.target.value })}
                              placeholder={t('stepNotePlaceholder')}
                            />
                          </Field>
                        </div>
                      </>
                    ) : (
                      <>
                        <Field label={t('guideStepTitleZh')}>
                          <input
                            className="input"
                            value={s.title_zh}
                            onChange={(e) => setStep(idx, { title_zh: e.target.value })}
                            placeholder={t('stepTitleZhPlaceholder')}
                          />
                        </Field>
                        <Field as="div" label={t('guideStepBodyZh')}>
                          <div className="stack-xs">
                            <div className="chips">
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_zh: `${s.body_zh}**\u91cd\u70b9**` })
                                }
                              >
                                {t('fmtBold')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_zh: `${s.body_zh}${s.body_zh ? '\n' : ''}\u6ce8\u610f\uff1a` })
                                }
                              >
                                {t('fmtNote')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_zh: `${s.body_zh}${s.body_zh ? '\n' : ''}\u63d0\u793a\uff1a` })
                                }
                              >
                                {t('fmtTip')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_zh: `${s.body_zh}${s.body_zh ? '\n' : ''}\u8b66\u544a\uff1a` })
                                }
                              >
                                {t('fmtWarning')}
                              </button>
                              <button
                                type="button"
                                className="chip"
                                onClick={() =>
                                  setStep(idx, { body_zh: `${s.body_zh}${s.body_zh ? ' ' : ''}\`code\`` })
                                }
                              >
                                {t('fmtCode')}
                              </button>
                            </div>
                            <textarea
                              className="input"
                              aria-label={t('guideStepBodyZh')}
                              rows={2}
                              value={s.body_zh}
                              onChange={(e) => setStep(idx, { body_zh: e.target.value })}
                              placeholder={t('stepBodyZhPlaceholder')}
                            />
                          </div>
                        </Field>
                        <div className="form-grid two">
                          <Field label={t('stepNoteKind')}>
                            <select
                              className="input"
                              value={s.note_kind ?? 'tip'}
                              onChange={(e) => setStep(idx, { note_kind: e.target.value as GuideStep['note_kind'] })}
                            >
                              <option value="tip">{t('noteKindTip')}</option>
                              <option value="note">{t('noteKindNote')}</option>
                              <option value="warning">{t('noteKindWarning')}</option>
                              <option value="important">{t('noteKindImportant')}</option>
                            </select>
                          </Field>
                          <Field label={t('stepNoteZh')}>
                            <input
                              className="input"
                              value={s.note_zh ?? ''}
                              onChange={(e) => setStep(idx, { note_zh: e.target.value })}
                              placeholder={t('stepNotePlaceholder')}
                            />
                          </Field>
                        </div>
                      </>
                    )}

                    {/* Optional Step Screenshot */}
                    <Field as="div" label={t('stepScreenshot')}>
                      <PhotoAttach
                        fileId={s.image_file_id ?? null}
                        onChange={(fid) => setStep(idx, { image_file_id: fid })}
                      />
                    </Field>

                    {/* Link Picker */}
                    <Field as="div" label={t('guideStepLink')}>
                      <div className="stack-xs">
                        <select
                          className="input"
                          aria-label={t('guideStepLink')}
                          value={
                            !customLinks.has(idx) && APP_PAGES.some((p) => p.value === s.link)
                              ? s.link
                              : 'custom'
                          }
                          onChange={(e) => {
                            const val = e.target.value;
                            setCustom(idx, val === 'custom');
                            if (val !== 'custom') setStep(idx, { link: val });
                          }}
                        >
                          {APP_PAGES.map((p) => (
                            <option key={p.value} value={p.value}>
                              {p.key ? `${tl(p.key)} (${p.value})` : t('noLink')}
                            </option>
                          ))}
                          <option value="custom">{t('customPath', 'Custom path…')}</option>
                        </select>

                        {(customLinks.has(idx) || !APP_PAGES.some((p) => p.value === s.link)) && (
                          <input
                            className="input"
                            aria-label={t('customPath', 'Custom path…')}
                            value={s.link}
                            placeholder="/admin/rides"
                            onChange={(e) => setStep(idx, { link: e.target.value })}
                          />
                        )}
                        {(customLinks.has(idx) || !APP_PAGES.some((p) => p.value === s.link)) && (
                          <p className="small muted">{t('customPathHint')}</p>
                        )}
                      </div>
                    </Field>
                  </div>
                ))}
              </div>
            </Card>
          </div>

          {/* Right Column: Live Preview */}
          <div className="stack" style={{ position: 'sticky', top: 20 }}>
            <Card className="stack">
              <div className="row between nowrap">
                <div className="row nowrap gap-xs align-center">
                  <Eye size={18} className="muted" />
                  <h3 style={{ margin: 0 }}>{t('livePreview', 'Live Preview')}</h3>
                </div>
                <div className="segmented-control">
                  <button
                    type="button"
                    aria-pressed={previewLang === 'en'}
                    className={`segmented-item ${previewLang === 'en' ? 'active' : ''}`}
                    onClick={() => setPreviewLang('en')}
                  >
                    {t('langEn')}
                  </button>
                  <button
                    type="button"
                    aria-pressed={previewLang === 'zh'}
                    className={`segmented-item ${previewLang === 'zh' ? 'active' : ''}`}
                    onClick={() => setPreviewLang('zh')}
                  >
                    {t('langZh')}
                  </button>
                </div>
              </div>

              <div className="stack-xs" style={{ borderBottom: '1px solid var(--border)', paddingBottom: 'var(--space-3)' }}>
                <h2>{previewLang === 'en' ? f.title_en || t('previewTitleEn') : f.title_zh || t('previewTitleZh')}</h2>
                <p className="muted small">
                  {previewLang === 'en' ? f.summary_en || t('previewSummaryEn') : f.summary_zh || t('previewSummaryZh')}
                </p>
                <div className="row nowrap gap-xs">
                  <span className="pill tone-blue tiny">{f.audience === 'member' ? t('audienceMembers') : t('audienceStaff')}</span>
                  {!f.published && <span className="pill tone-warning tiny">{t('guideDraft')}</span>}
                </div>
              </div>

              <GuideSteps
                steps={f.steps}
                lang={previewLang}
                readOnly
              />
            </Card>
          </div>
        </div>

        {/* Publish Checklist Modal */}
        {checklistOpen && (
          <Modal
            title={t('publishChecklist', 'Publish Checklist')}
            onClose={() => setChecklistOpen(false)}
            size="md"
          >
            <div className="stack">
              <p className="muted">
                {gaps.length === 0
                  ? t('checklistAllComplete', 'All checklist items complete!')
                  : t('checklistHasGaps', 'This guide has missing fields. We recommend completing both languages before publishing:')}
              </p>

              {gaps.length > 0 && (
                <div className="card tight notice warning stack-xs">
                  {gaps.map((gap, i) => (
                    <div key={i} className="small">
                      • {gap}
                    </div>
                  ))}
                </div>
              )}

              <div className="btn-row">
                <Button
                  variant="primary"
                  onClick={() => {
                    setChecklistOpen(false);
                    saveGuide(true);
                  }}
                >
                  {gaps.length > 0 ? t('publishAnyway', 'Publish anyway') : t('publishNow', 'Publish now')}
                </Button>
                <Button variant="secondary" onClick={() => setChecklistOpen(false)}>
                  {tc('cancel')}
                </Button>
              </div>
            </div>
          </Modal>
        )}
      </form>
    </Page>
  );
}
