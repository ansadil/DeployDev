/**
 * @file Arabic settings view and app lock card messages.
 *
 * @module i18n/messages/ar/settings
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T07:56:36Z
 *
 * @changelog
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created Arabic settings message catalog
 */
export default {
  header: {
    title: 'الإعدادات',
    subtitle: 'إعدادات مساحة العمل الافتراضية والمظهر وقفل التطبيق وسلوك البيانات المحلية.',
    discard: 'تجاهل',
    saving: 'جارٍ الحفظ…',
    save: 'حفظ الإعدادات',
  },
  general: {
    title: 'إعدادات مساحة العمل الافتراضية',
    subtitle: 'مكان حفظ الملفات المُدارة ومعدّل تحديث الحالة المباشرة.',
    baseDirLabel: 'المجلد الأساسي على المضيفين',
    baseDirHint:
      'تستخدم المشاريع الجديدة {projectsPath} وتستخدم الحزم الجديدة {stacksPath} افتراضياً. تحتفظ العناصر الحالية بمساراتها.',
    pollLabel: 'فترة التحديث المباشر',
    pollHint: 'تُستخدم لتوفر المضيفين وإحصاءات الحاويات وحالة خدمات compose أثناء ظهور النافذة.',
    poll2: 'كل ثانيتين (سريع)',
    poll3: 'كل 3 ثوانٍ',
    poll5: 'كل 5 ثوانٍ (متوازن)',
    poll10: 'كل 10 ثوانٍ',
    poll15: 'كل 15 ثانية',
    poll30: 'كل 30 ثانية (حركة منخفضة)',
    logLinesLabel: 'عدد أسطر السجل الافتراضي',
    logLinesHint: 'طول المقطع المطلوب عند متابعة سجلات الحاويات أو الخدمات (50 – 5000).',
    confirmLabel: 'تأكيد الإجراءات المدمرة',
    confirmHint: 'اسأل قبل إزالة الحاويات أو الصور أو الأحجام أو الشبكات أو خدمات المشروع أو حذف السجلات.',
  },
  appearance: {
    title: 'المظهر',
    subtitle:
      'بدّل بين الثيمات الزجاجية الداكنة والفاتحة، واختر لون التمييز الذي يلوّن الإبرازات والأزرار والتوهجات، واختر لغة الواجهة.',
    themeLabel: 'ثيم الألوان',
    themeDark: 'داكن',
    themeDarkHint: 'أسطح زجاجية عميقة بإبرازات نيون',
    themeLight: 'فاتح',
    themeLightHint: 'أسطح بيضاء مصنفرة بلمسات ناعمة',
    accentLabel: 'لوحة لون التمييز',
    accentCyan: 'سماوي',
    accentViolet: 'بنفسجي',
    accentEmerald: 'زمردي',
    accentAmber: 'كهرماني',
    accentRose: 'وردي',
    languageLabel: 'لغة الواجهة',
    languageEnglish: 'English',
    languageEnglishHint: 'واجهة من اليسار إلى اليمين بتسميات إنجليزية',
    languageArabic: 'العربية',
    languageArabicHint: 'واجهة من اليمين إلى اليسار بتسميات عربية',
    typographyNote:
      'تستخدم الخطوط Inter Variable و JetBrains Mono Variable المضمّنة محلياً؛ وتأتي الأيقونات من مجموعة Material Design Icons المضمّنة محلياً. لا تُحمَّل أي أصول واجهة من CDN.',
  },
  preview: {
    primary: 'إجراء رئيسي',
    secondary: 'ثانوي',
    accentPill: 'شارة التمييز',
    running: 'قيد التشغيل',
    failed: 'فشل',
  },
  toasts: {
    baseDirRequired: 'المجلد الأساسي مطلوب',
    saved: 'تم حفظ الإعدادات',
    loadFailed: 'تعذّر تحميل الإعدادات: {error}',
  },
  lock: {
    title: 'قفل التطبيق',
    subtitle: 'اطلب كلمة مرورك قبل فتح DeployDev على هذا الحاسوب.',
    enabled: 'مُفعّل',
    off: 'متوقف',
    newPasswordLabel: 'كلمة مرور التطبيق الجديدة',
    newPasswordPlaceholder: '8 أحرف على الأقل',
    confirmPasswordLabel: 'تأكيد كلمة المرور',
    confirmPasswordPlaceholder: 'أعد إدخال كلمة المرور',
    hidePassword: 'إخفاء كلمة المرور',
    showPassword: 'إظهار كلمة المرور',
    hint: 'استخدم من 8 إلى 128 حرفاً. تُخزَّن كلمة المرور مُشفّرة بـ Argon2 في قاعدة البيانات المحلية؛ ولا تُحفظ كلمة المرور الأصلية أو تُعرض مرة أخرى. سيقفل DeployDev عند التشغيل وكلما اخترت قفل التطبيق.',
    enabling: 'جارٍ التفعيل…',
    enable: 'تفعيل قفل التطبيق',
    sessionNote: 'تبقى الجلسة الحالية مفتوحة بعد التفعيل.',
    validationTooShort: 'يجب ألا تقل كلمة المرور عن 8 أحرف',
    validationTooLong: 'يجب ألا تزيد كلمة المرور عن 128 حرفاً',
    validationMismatch: 'كلمتا المرور غير متطابقتين',
    currentRequired: 'أدخل كلمة المرور الحالية',
    sameAsCurrent: 'يجب أن تختلف كلمة المرور الجديدة عن الحالية',
    enabledToast: 'تم تفعيل قفل التطبيق. سيطلب DeployDev كلمة المرور هذه عند التشغيل.',
    passwordUpdatedToast: 'تم تحديث كلمة مرور التطبيق',
    disabledToast: 'تم إيقاف قفل التطبيق وإزالة كلمة المرور المحفوظة',
    activeTitle: 'حماية كلمة المرور نشطة',
    activeText: 'يبدأ DeployDev مقفلاً ويُفرغ بيانات مساحة العمل حتى تُدخل كلمة المرور.',
    lockNow: 'اقفل الآن',
    changePassword: 'تغيير كلمة المرور',
    disable: 'إيقاف قفل التطبيق',
    changeTitle: 'تغيير كلمة مرور التطبيق',
    currentPasswordLabel: 'كلمة المرور الحالية',
    currentPasswordPlaceholder: 'تحقّق من كلمة المرور الحالية',
    newPasswordTitle: 'كلمة المرور الجديدة',
    confirmNewPasswordLabel: 'تأكيد كلمة المرور الجديدة',
    repeatNewPasswordPlaceholder: 'أعد إدخال كلمة المرور الجديدة',
    updating: 'جارٍ التحديث…',
    updatePassword: 'تحديث كلمة المرور',
    disableTitle: 'إيقاف قفل التطبيق',
    disableText:
      'يؤدي الإيقاف إلى إزالة كلمة المرور المحفوظة. سيفتح DeployDev دون طلب كلمة مرور حتى يُفعَّل القفل مرة أخرى.',
    disabling: 'جارٍ الإيقاف…',
  },
  data: {
    title: 'البيانات المحلية وبيانات الاعتماد',
    subtitle: 'كل شيء يبقى على هذا الحاسوب؛ الأسرار لا تصل إلى الواجهة أبداً.',
    sqliteTitle: 'قاعدة بيانات SQLite',
    sqliteText:
      'تُخزَّن المضيفون والمشاريع وملفات compose وملفات البيئة والحزم المُدارة وعمليات النشر والسجلات وكلمة مرور القفل المُشفّرة في {file} داخل مجلد بيانات التطبيق.',
    vaultTitle: 'الخزنة المشفرة',
    vaultText:
      'تُختم كلمات مرور SSH والمفاتيح الخاصة بـ AES-256-GCM في {file}. أوامر السرد تبلّغ فقط عن وجود بيانات اعتماد مخزّنة.',
    keyTitle: 'المفتاح الرئيسي ومفاتيح المضيفين',
    keyText:
      'يُحفظ مفتاح الخزنة في Windows Credential Manager مع ملف احتياطي محمي. تُثبَّت بصمات مفاتيح مضيفي SSH عند أول اختبار ناجح وتُتحقق في كل اتصال.',
  },
}
