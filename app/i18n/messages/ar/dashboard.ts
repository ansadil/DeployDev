/**
 * @file Arabic dashboard messages.
 *
 * @module i18n/messages/ar/dashboard
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T07:56:36Z
 *
 * @changelog
 *   - 2027-01-01T07:56:36Z | by AI Agent | Created Arabic dashboard message catalog
 */
export default {
  hero: {
    badge: 'مركز التحكم',
    title: 'انشر الحزم على أي مضيف Docker من واجهة واحدة.',
    subtitle:
      'احتفظ بملفات compose ومتغيرات البيئة معاً، وانشر المشروع كاملاً أو خدمة واحدة، وتابع السجلات المباشرة وراقب تحديث حالة كل حاوية تلقائياً.',
    newProject: 'مشروع جديد',
    manageHosts: 'إدارة المضيفين',
    refreshEverything: 'تحديث الكل',
  },
  stats: {
    hostsOnline: 'المضيفون المتصلون',
    enginesResponding: 'محركات Docker المستجيبة',
    projects: 'المشاريع',
    servicesDefined: '{count} خدمات مُعرّفة',
    envFiles: 'ملفات البيئة',
    variantsReady: 'نسخ جاهزة للنشر',
    recentWins: 'نجاحات حديثة',
    successfulOps: 'عمليات حديثة ناجحة',
  },
  hosts: {
    title: 'حالة المضيفين',
    subtitle: 'توفر Docker daemon المباشر',
    viewAll: 'عرض الكل ←',
    emptyTitle: 'لا توجد مضيفون متصلون',
    emptyHint: 'اتصل بمحرك Docker المحلي أو بخادم SSH لبدء إدارة الحاويات.',
    addHost: 'إضافة مضيف',
    localSocket: 'مقبس Docker المحلي',
    checking: 'جارٍ الفحص',
  },
  projects: {
    title: 'المشاريع',
    subtitle: 'انتقل مباشرة إلى مساحة عمل الحزمة',
    viewAll: 'عرض الكل ←',
    emptyTitle: 'لا توجد مشاريع بعد',
    emptyHint:
      'يجمع المشروع ملف compose ومتغيرات البيئة وسجل النشر. أنشئ مشروعاً للنشر بنقرة واحدة.',
    createProject: 'إنشاء مشروع',
    servicesCount: 'الخدمات: {count}',
    fallbackName: 'مشروع',
  },
  recent: {
    title: 'عمليات النشر الأخيرة',
    subtitle: 'أحدث عمليات النشر ودورة الحياة عبر جميع المشاريع',
    refreshTitle: 'تحديث',
    emptyTitle: 'لم يتم نشر أي شيء بعد',
    emptyHint: 'ستظهر هنا كل عملية نشر أو سحب أو دورة حياة مع مدتها ونتيجتها.',
  },
}
