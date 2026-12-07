import { useState } from "react";

import gplText from "../../../LICENSE?raw";
import thirdPartyText from "../../../docs/THIRD-PARTY.md?raw";
import oflText from "../assets/fonts/OFL-fusion-pixel.txt?raw";
import { Modal } from "../components/overlay";
import { Button, Segmented } from "../components/ui";
import { t } from "../lib/i18n";
import { usePick } from "../store";

type Tab = "gpl" | "ofl" | "thirdParty";

const REPOSITORY = "https://github.com/saudademjj/islet-launcher";

const TEXTS: Record<Tab, { label: string; content: string }> = {
  gpl: { label: "GPL-3.0", content: gplText },
  ofl: { label: "Fusion Pixel (OFL-1.1)", content: oflText },
  thirdParty: { label: "THIRD-PARTY", content: thirdPartyText },
};

export function LicenseDialog() {
  const s = usePick((s) => ({ closeModal: s.closeModal, copy: s.copy, openUrl: s.openUrl }));
  const [tab, setTab] = useState<Tab>("gpl");
  const current = TEXTS[tab];
  return (
    <Modal
      wide
      title={t("开源许可", "Open-source licenses")}
      subtitle={t("草岛（Islet）主协议、内置字体许可与第三方组件声明", "Islet license, embedded font license, and third-party notices")}
      onClose={s.closeModal}
      footer={
        <>
          <Button variant="ghost" icon="external" onClick={() => void s.openUrl(REPOSITORY)} style={{ marginRight: "auto" }}>
            {t("源代码", "Source code")}
          </Button>
          <Button variant="ghost" icon="copy" onClick={() => void s.copy(current.content, current.label)}>
            {t("复制全文", "Copy text")}
          </Button>
          <Button onClick={s.closeModal}>{t("关闭", "Close")}</Button>
        </>
      }
    >
      <div className="license-dialog">
        <div>
          <Segmented
            value={tab}
            onChange={setTab}
            options={[
              { value: "gpl", label: "GPL-3.0" },
              { value: "ofl", label: "OFL-1.1" },
              { value: "thirdParty", label: t("第三方组件", "Third-party") },
            ]}
          />
        </div>
        <pre className="license-text selectable">{current.content}</pre>
      </div>
    </Modal>
  );
}
