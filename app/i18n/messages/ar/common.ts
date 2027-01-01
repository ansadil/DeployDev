/**
 * @file Arabic common messages shared across the app shell, stores and formatters.
 *
 * @module i18n/messages/ar/common
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T11:25:00Z
 *
 * @changelog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Added type-to-confirm prompt and placeholder messages for critical deletes
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created Arabic common message catalog
 */
export default {
  actions: {
    cancel: 'إلغاء',
    confirm: 'تأكيد',
    close: 'إغلاق',
    save: 'حفظ',
    discard: 'تجاهل',
    delete: 'حذف',
    remove: 'إزالة',
    edit: 'تعديل',
    add: 'إضافة',
    create: 'إنشاء',
    open: 'فتح',
    refresh: 'تحديث',
    retry: 'إعادة المحاولة',
    back: 'رجوع',
  },
  confirm: {
    typeToConfirm: 'اكتب «{name}» لتأكيد هذا الإجراء.',
    typeToConfirmPlaceholder: '{name}',
  },
  nav: {
    dashboard: 'لوحة التحكم',
    hosts: 'المضيفون',
    host: 'مضيف',
    projects: 'المشاريع',
    project: 'مشروع',
    settings: 'الإعدادات',
  },
  status: {
    success: 'نجاح',
    failed: 'فشل',
    running: 'قيد التشغيل',
    info: 'معلومات',
    cancelled: 'ملغي',
    paused: 'متوقف مؤقتاً',
    online: 'متصل',
    offline: 'غير متصل',
    error: 'خطأ',
    checking: 'جارٍ الفحص…',
    created: 'تم الإنشاء',
    restarting: 'جارٍ إعادة التشغيل',
    exited: 'متوقف',
    dead: 'منتهي',
    removing: 'جارٍ الإزالة',
    unhealthy: 'غير سليم',
    up: 'يعمل',
    healthy: 'سليم',
    unknown: 'غير معروف',
  },
  time: {
    justNow: 'الآن',
    secondsAgo: 'منذ {n} ثانية',
    minutesAgo: 'منذ {n} دقيقة',
    hoursAgo: 'منذ {n} ساعة',
    daysAgo: 'منذ {n} يوم',
  },
  duration: {
    ms: '{n} مللي ثانية',
    seconds: '{n} ث',
    minutesSeconds: '{m} د {s} ث',
  },
  history: {
    deploy: 'نشر المشروع',
    deployService: 'نشر الخدمة',
    pull: 'سحب الصور',
    start: 'تشغيل',
    stop: 'إيقاف',
    restart: 'إعادة تشغيل',
    recreate: 'إعادة إنشاء',
    down: 'إيقاف',
    removeService: 'إزالة الخدمة',
    scale: 'توسيع النطاق',
  },
  shell: {
    tagline: 'مساحة عمل النشر',
    newProject: 'مشروع جديد',
    locking: 'جارٍ القفل…',
    lockApp: 'قفل التطبيق',
    hostsOnline: '{online} / {total} متصل',
    engineNote: 'محركات Docker المحلية وعبر SSH ببيانات اعتماد مشفرة.',
    version: 'DeployDev v1.0 · Eng.Adel',
    closeTab: 'إغلاق علامة التبويب',
    closeOthers: 'إغلاق التبويبات الأخرى',
    refreshData: 'تحديث البيانات',
    couldNotStart: 'تعذّر تشغيل DeployDev',
    starting: 'جارٍ تشغيل DeployDev',
    checkingLock: 'جارٍ التحقق من قفل التطبيق وتجهيز مساحة العمل…',
    couldNotLoadSettings: 'تعذّر تحميل الإعدادات: {error}',
    startupRefreshFailed: 'فشل تحديث بيانات البدء: {error}',
  },
  unsaved: {
    title: 'تغييرات غير محفوظة',
    subtitle: 'لم يتم حفظ تعديلاتك بعد.',
    message:
      'إذا تابعت الآن، سيتم فقدان النص غير المحفوظ التالي. احفظ التغييرات أولاً، أو تجاهلها وتابع، أو ابقَ في هذه الشاشة لمتابعة التعديل.',
    stay: 'البقاء',
    ignoreAndGo: 'تجاهل والمتابعة',
    saveAndGo: 'حفظ والمتابعة',
    saving: 'جارٍ الحفظ…',
    saveFailed: 'تعذّر حفظ {label}. تحقّق من النموذج وحاول مرة أخرى.',
  },
  log: {
    waitingForOutput: 'بانتظار المخرجات…',
    running: 'قيد التشغيل',
    finishedWithErrors: 'انتهى مع أخطاء',
    finished: 'انتهى',
    cancelOperation: 'إلغاء العملية',
    noOutput: '(لا توجد مخرجات سجل)',
  },
  base: {
    close: 'إغلاق',
  },
  host: {
    unknown: 'مضيف غير معروف',
  },
  statusPill: {
    unknown: 'غير معروف',
  },
}
