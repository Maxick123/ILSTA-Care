import type { LucideIcon } from 'lucide-react';
import { Activity, AppWindow, Bot, House, Network, RotateCcw, Settings2, Wrench } from 'lucide-react';

export type SectionId = 'dashboard' | 'diagnostics' | 'repair' | 'apps' | 'network' | 'assistant' | 'recovery' | 'settings';
export type RouteId = string;

export interface SectionDefinition {
  id: SectionId;
  title: string;
  icon: LucideIcon;
  routes: { id: RouteId; label: string }[];
}

export const sections: SectionDefinition[] = [
  { id: 'dashboard', title: 'Главная', icon: House, routes: [
    { id: 'dashboard', label: 'Обзор' }, { id: 'dashboard/computer', label: 'Мой компьютер' },
  ] },
  { id: 'diagnostics', title: 'Диагностика', icon: Activity, routes: [
    { id: 'diagnostics', label: 'Обзор' }, { id: 'diagnostics/quick', label: 'Быстрая проверка' },
    { id: 'diagnostics/full', label: 'Полная диагностика' }, { id: 'diagnostics/deep', label: 'Глубокая диагностика' },
    { id: 'diagnostics/custom', label: 'Выборочная проверка' }, { id: 'diagnostics/hardware', label: 'Оборудование' },
    { id: 'diagnostics/storage', label: 'Накопители' }, { id: 'diagnostics/temperatures', label: 'Температуры' },
    { id: 'diagnostics/windows', label: 'Windows' }, { id: 'diagnostics/results', label: 'Результаты' },
  ] },
  { id: 'repair', title: 'Ремонт и оптимизация', icon: Wrench, routes: [
    { id: 'repair', label: 'Производительность' }, { id: 'repair/system', label: 'Ремонт системы' },
    { id: 'repair/startup', label: 'Автозагрузка' }, { id: 'repair/storage', label: 'Очистка накопителей' },
    { id: 'repair/recommendations', label: 'Рекомендации' }, { id: 'repair/history', label: 'История изменений' },
    { id: 'repair/rollback', label: 'Откат операций' },
  ] },
  { id: 'apps', title: 'Приложения и драйверы', icon: AppWindow, routes: [
    { id: 'apps', label: 'Установленные' }, { id: 'apps/doctor', label: 'Диагностика приложений' },
    { id: 'apps/updates', label: 'Обновления' }, { id: 'apps/drivers', label: 'Драйверы' },
    { id: 'apps/dependencies', label: 'Системные зависимости' }, { id: 'apps/install', label: 'Установка' },
    { id: 'apps/remove', label: 'Удаление' },
  ] },
  { id: 'network', title: 'Сеть и игры', icon: Network, routes: [
    { id: 'network', label: 'Интернет' }, { id: 'network/diagnostics', label: 'Диагностика сети' },
    { id: 'network/interfaces', label: 'Wi-Fi и Ethernet' }, { id: 'network/router', label: 'Маршрутизатор' },
    { id: 'network/devices', label: 'Устройства' }, { id: 'network/gaming', label: 'Игровой режим' },
    { id: 'network/game-diagnostics', label: 'Диагностика игр' },
  ] },
  { id: 'assistant', title: 'ИИ-помощник', icon: Bot, routes: [
    { id: 'assistant', label: 'Ассистент' }, { id: 'assistant/analysis', label: 'Анализ ПК' },
    { id: 'assistant/guides', label: 'Инструкции и видео' }, { id: 'assistant/screen', label: 'Помощь на экране' },
    { id: 'assistant/history', label: 'История диалогов' },
  ] },
  { id: 'recovery', title: 'Восстановление и облако', icon: RotateCcw, routes: [
    { id: 'recovery', label: 'Восстановление Windows' }, { id: 'recovery/points', label: 'Точки восстановления' },
    { id: 'recovery/local-backup', label: 'Локальные копии' }, { id: 'recovery/reinstall', label: 'Переустановка Windows' },
    { id: 'recovery/media', label: 'Загрузочные носители' }, { id: 'recovery/cloud', label: 'ILSTA Cloud' },
    { id: 'recovery/data', label: 'Восстановление данных' }, { id: 'recovery/storage', label: 'Управление хранилищем' },
  ] },
  { id: 'settings', title: 'Настройки', icon: Settings2, routes: [
    { id: 'settings', label: 'Общие' }, { id: 'settings/appearance', label: 'Внешний вид' },
    { id: 'settings/performance', label: 'Производительность' }, { id: 'settings/notifications', label: 'Уведомления' },
    { id: 'settings/privacy', label: 'Конфиденциальность' }, { id: 'settings/security', label: 'Безопасность' },
    { id: 'settings/ai', label: 'ИИ-помощник' }, { id: 'settings/connectivity', label: 'Подключение' },
    { id: 'settings/history', label: 'История действий' }, { id: 'settings/feedback', label: 'Обратная связь' },
    { id: 'settings/about', label: 'О программе' },
  ] },
];

export function findSection(route: string): SectionDefinition {
  return sections.find((section) => section.routes.some((entry) => entry.id === route)) ?? sections[0];
}

export function findRouteLabel(route: string): string {
  return findSection(route).routes.find((entry) => entry.id === route)?.label ?? 'Обзор';
}

export function isKnownRoute(route: string): boolean {
  return sections.some((section) => section.routes.some((entry) => entry.id === route));
}
