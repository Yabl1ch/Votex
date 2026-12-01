import React, { useState, useEffect } from "react";
import {
  Server,
  Globe,
  Key,
  Zap,
  Activity,
  AlertTriangle,
  CheckCircle2,
  Copy,
  Check,
  Shield,
  ArrowRight,
  ExternalLink,
  Layers,
} from "lucide-react";
import { BentoGrid, BentoCard, GlassButton, GlassInput, StatusBadge } from "../components/bento";
import { TerminalView } from "../components/terminal/TerminalView";
import { useAppStore } from "../store";
import type { ConnectionTestResult, VotexReport } from "../types";

export const isValidIPv4 = (ip: string): boolean => {
  const trimmed = ip.trim();
  const ipv4Regex =
    /^(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}$/;
  return ipv4Regex.test(trimmed);
};

export const isValidPort = (port: number): boolean => {
  return Number.isInteger(port) && port >= 1 && port <= 65535;
};

export const ProvisioningPage: React.FC = () => {
  const {
    vpsConfig,
    setVpsConfig,
    sshTimeout,
    status,
    setStatus,
    progress,
    setProgress,
    logs,
    appendLog,
    clearLogs,
    report,
    setReport,
    setMetrics,
    autoSaveVault,
    error,
    setError,
    isConnected,
    setIsConnected,
    setLatency,
    setActiveTab,
    saveVpsToVault,
  } = useAppStore();

  const [copiedUrl, setCopiedUrl] = useState(false);
  const [validationError, setValidationError] = useState<string | null>(null);
  const [portInput, setPortInput] = useState<string>(String(vpsConfig.port || 22));

  useEffect(() => {
    const storePortStr = String(vpsConfig.port || 22);
    setPortInput((prev) => {
      if (prev === "") return prev;
      return prev === storePortStr ? prev : storePortStr;
    });
  }, [vpsConfig.port]);

  // Validate form fields
  const validateForm = (): boolean => {
    setValidationError(null);
    setError(null);

    const host = vpsConfig.host.trim();
    if (!host) {
      setValidationError("Укажите IP-адрес целевого VPS сервера");
      return false;
    }
    if (!isValidIPv4(host)) {
      setValidationError("Некорректный IPv4 адрес. Пример правильного формата: 89.125.126.90");
      return false;
    }

    const portNum = Number(portInput.trim());
    if (!portInput.trim() || !isValidPort(portNum)) {
      setValidationError("SSH-порт должен быть целым числом в диапазоне 1–65535 (по умолчанию 22)");
      return false;
    }

    return true;
  };

  // Test Connection Handler
  const handleTestConnection = async () => {
    if (!validateForm()) return;

    const port = Number(portInput.trim()) || 22;
    setVpsConfig({ port });
    setError(null);
    setStatus("testing");
    appendLog(`==> [VOTEX-STEP] Проверка доступности порта ${port} на узле ${vpsConfig.host.trim()}...`);

    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<ConnectionTestResult>("test_connection", {
        host: vpsConfig.host.trim(),
        port,
      });

      if (res.reachable) {
        setIsConnected(true);
        setLatency(res.latency_ms ?? 25);
        appendLog(`[OK] Порт ${res.port} доступен! Задержка отклика: ${res.latency_ms ?? 0} мс.`);
        setStatus("idle");
      } else {
        setIsConnected(false);
        const errMsg = res.error || "Сервер недоступен. Проверьте IP-адрес и настройки брандмауэра.";
        setError(errMsg);
        appendLog(`[ERROR] Не удалось подключиться к ${res.host}:${res.port}. ${errMsg}`);
        setStatus("error");
      }
    } catch (err) {
      const errMsg = err instanceof Error ? err.message : String(err);
      console.error("Tauri test_connection error:", err);
      setError(`Ошибка проверки соединения: ${errMsg}`);
      appendLog(`[ERROR] Не удалось подключиться к ${vpsConfig.host.trim()}:${vpsConfig.port}. ${errMsg}`);
      setIsConnected(false);
      setStatus("error");
    }
  };

  // Run Provisioning Handler
  const handleRunProvisioning = async () => {
    if (!validateForm()) return;

    const password = vpsConfig.password?.trim() || "";
    if (!password) {
      setValidationError("Введите пароль пользователя root для установки и харднинга");
      return;
    }

    const port = Number(portInput.trim()) || 22;
    const trimmedHost = vpsConfig.host.trim();
    setVpsConfig({ port });

    clearLogs();
    setError(null);
    setValidationError(null);
    if (trimmedHost !== report?.server_ip) {
      setMetrics(null);
      setLatency(null);
    }
    setStatus("provisioning");
    setProgress(10);
    appendLog(`==> [VOTEX-STEP] [1/7] Установка безопасного SSH-соединения с ${trimmedHost}:${port}...`);

    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const finalReport = await invoke<VotexReport>("run_provisioning", {
        host: trimmedHost,
        port,
        username: vpsConfig.username.trim() || "root",
        password,
        timeoutSecs: sshTimeout,
      });

      setReport(finalReport);
      setStatus("success");
      setProgress(100);
      setIsConnected(true);
      setLatency(finalReport.benchmark?.latency_ms ?? null);
      appendLog("[OK] [7/7] Настройка, харднинг и бенчмарк успешно завершены!");

      // Preserve complete metadata in encrypted Vault
      if (autoSaveVault) {
        await saveVpsToVault({
          host: finalReport.server_ip,
          port,
          username: vpsConfig.username.trim() || "root",
          subscription_token: finalReport.subscription_token,
          subscription_url: finalReport.subscription_url,
          updated_at: new Date().toISOString(),
          sni_domain: finalReport.reality_sni,
          client_uuid: finalReport.uuid,
          reality_public_key: finalReport.reality_public_key,
          short_id: finalReport.short_id,
        });
      }
    } catch (err) {
      const errMsg = err instanceof Error ? err.message : String(err);
      console.error("Tauri run_provisioning error:", err);
      setError(errMsg);
      appendLog(`[ERROR] Ошибка провизионирования VPS: ${errMsg}`);
      setStatus("error");
      setIsConnected(false);
    }
  };

  const copySubscriptionLink = async () => {
    const url = report?.subscription_url;
    if (!url) return;
    try {
      await navigator.clipboard.writeText(url);
      setCopiedUrl(true);
      setTimeout(() => setCopiedUrl(false), 2000);
    } catch {
      // ignore
    }
  };

  return (
    <div className="space-y-4 animate-fadeIn">
      {/* Page Header */}
      <div className="w-full max-w-7xl mx-auto px-4 sm:px-5 md:px-6 pt-4 pb-2">
        <h1 className="text-2xl sm:text-3xl font-bold tracking-tight text-[#ECFDF5] font-sans">
          Мастер автоматической установки VPS
        </h1>
        <p className="text-sm text-[#A7F3D0]/70 mt-1">
          Развертывание 5 протоколов обхода блокировок, харднинг ядра Linux и автогенерация подписки
        </p>
      </div>

      <BentoGrid cols={12}>
        {/* Left Column: VPS Form & Actions (Col 5) */}
        <div className="lg:col-span-5 flex flex-col gap-4">
          <BentoCard
            glow
            icon={<Server className="w-5 h-5 text-[#4ADE80]" />}
            title="Параметры целевого сервера"
            subtitle="Ubuntu 22.04 / 24.04 или Debian 11 / 12"
            badge={
              <StatusBadge
                status={isConnected ? "online" : "neutral"}
                label={isConnected ? "Готов к установке" : "Ожидание ввода"}
              />
            }
          >
            <div className="space-y-3.5 my-2">
              <div className="grid grid-cols-3 gap-3">
                <div className="col-span-2">
                  <GlassInput
                    label="IP-адрес сервера (IPv4)"
                    placeholder="89.125.126.90"
                    value={vpsConfig.host}
                    onChange={(e) => {
                      setValidationError(null);
                      setVpsConfig({ host: e.target.value });
                    }}
                    icon={<Globe className="w-4 h-4" />}
                  />
                </div>
                <div>
                  <GlassInput
                    label="SSH Порт"
                    placeholder="22"
                    value={portInput}
                    onChange={(e) => {
                      const val = e.target.value.replace(/[^\d]/g, "");
                      setValidationError(null);
                      setPortInput(val);
                      const parsed = Number(val);
                      if (parsed >= 1 && parsed <= 65535) {
                        setVpsConfig({ port: parsed });
                      }
                    }}
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <GlassInput
                  label="Пользователь"
                  placeholder="root"
                  value={vpsConfig.username}
                  onChange={(e) => {
                    setValidationError(null);
                    setVpsConfig({ username: e.target.value });
                  }}
                  icon={<Server className="w-4 h-4" />}
                />
                <GlassInput
                  label="Пароль root"
                  placeholder="••••••••••••"
                  isPassword
                  value={vpsConfig.password || ""}
                  onChange={(e) => {
                    setValidationError(null);
                    setVpsConfig({ password: e.target.value });
                  }}
                  icon={<Key className="w-4 h-4" />}
                />
              </div>
            </div>

            {(validationError || error) && (
              <div className="flex items-start gap-2.5 p-3 rounded-xl bg-red-500/10 border border-red-500/25 text-red-300 text-xs my-2">
                <AlertTriangle className="w-4 h-4 shrink-0 text-red-400 mt-0.5" />
                <span>{validationError || error}</span>
              </div>
            )}

            {/* Action Buttons: 2 Neat Full-Width Rows (Fixes Overflow) */}
            <div className="flex flex-col gap-2.5 pt-3 mt-1 border-t border-[rgba(74,222,128,0.1)]">
              <GlassButton
                variant="primary"
                size="md"
                onClick={handleRunProvisioning}
                loading={status === "provisioning"}
                disabled={status === "testing"}
                icon={<Zap className="w-5 h-5" />}
                className="w-full justify-center"
              >
                Настроить и защитить сервер
              </GlassButton>

              <GlassButton
                variant="secondary"
                size="md"
                onClick={handleTestConnection}
                loading={status === "testing"}
                disabled={status === "provisioning"}
                icon={<Activity className="w-5 h-5 text-[#4ADE80]" />}
                className="w-full justify-center"
              >
                Проверить соединение
              </GlassButton>
            </div>
          </BentoCard>

          {/* Success Banner Card when Report is Available */}
          {report && status === "success" && (
            <BentoCard
              glow
              icon={<CheckCircle2 className="w-4 h-4 text-[#4ADE80]" />}
              title="Сервер успешно настроен и защищен"
              subtitle="Готово для подключения через мобильные и ПК клиенты"
            >
              <div className="space-y-3">
                <div className="p-3.5 rounded-xl bg-[rgba(8,20,15,0.85)] border border-[rgba(74,222,128,0.22)]">
                  <span className="text-[10px] text-[#A7F3D0]/70 uppercase font-semibold block mb-1">
                    Персональная ссылка подписки:
                  </span>
                  <div className="font-mono text-xs text-[#4ADE80] break-all mb-2.5 select-all">
                    {report.subscription_url}
                  </div>
                  <GlassButton
                    size="sm"
                    variant="primary"
                    onClick={copySubscriptionLink}
                    icon={copiedUrl ? <Check className="w-3.5 h-3.5 text-[#06100C]" /> : <Copy className="w-3.5 h-3.5" />}
                    className="w-full whitespace-nowrap"
                  >
                    {copiedUrl ? "Ссылка скопирована в буфер!" : "Копировать ссылку для Happ"}
                  </GlassButton>
                </div>

                {/* Quick Navigation Action Buttons */}
                <div className="grid grid-cols-3 gap-2 pt-1">
                  <GlassButton
                    size="sm"
                    variant="secondary"
                    onClick={() => setActiveTab("dashboard")}
                    icon={<ArrowRight className="w-3.5 h-3.5 text-[#4ADE80]" />}
                    className="whitespace-nowrap"
                  >
                    Перейти на Главную
                  </GlassButton>

                  <GlassButton
                    size="sm"
                    variant="secondary"
                    onClick={() => setActiveTab("subscription")}
                    icon={<ExternalLink className="w-3.5 h-3.5 text-[#4ADE80]" />}
                    className="whitespace-nowrap"
                  >
                    Открыть Подписку
                  </GlassButton>

                  <GlassButton
                    size="sm"
                    variant="secondary"
                    onClick={() => setActiveTab("reports")}
                    icon={<Layers className="w-3.5 h-3.5 text-[#4ADE80]" />}
                    className="whitespace-nowrap"
                  >
                    Смотреть Отчёты
                  </GlassButton>
                </div>
              </div>
            </BentoCard>
          )}

          <div className="p-3.5 rounded-2xl bg-[rgba(15,34,26,0.4)] border border-[rgba(74,222,128,0.12)] text-xs text-[#A7F3D0]/75 flex items-start gap-2.5">
            <Shield className="w-4 h-4 text-[#4ADE80] shrink-0 mt-0.5" />
            <span>
              Установка выполняется через асинхронный нативный модуль Rust. Ваши учетные данные локально шифруются в Vault с использованием AES-256-GCM и не покидают ваше устройство.
            </span>
          </div>
        </div>

        {/* Right Column: Live Streaming Terminal (Col 7) */}
        <div className="lg:col-span-7 flex flex-col h-[560px]">
          <TerminalView
            logs={logs}
            progress={progress}
            onClear={clearLogs}
            isStreaming={status === "provisioning"}
            title="Лог установки и харднинга VPS"
          />
        </div>
      </BentoGrid>
    </div>
  );
};
