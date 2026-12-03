//! Moderasjon: the right-click panel, how actions are sent, the nick list.

use super::rows::{Row, Rows};
use super::{Settings, Toggle};
use crate::Theme;

impl Settings {
    pub(super) fn moderation_rows<'a>(
        &'a self,
        theme: &'a Theme,
    ) -> Vec<Row<'a>> {
        let d = &self.draft;
        let mut rows = Rows::new(theme);

        rows.heading(self.t("sec_panel"));
        rows.add(
            &[self.t("panel"), self.t("panel_hint")],
            self.toggle(
                theme,
                self.t("panel"),
                Some(self.t("panel_hint")),
                d.panel,
                Toggle::Panel,
                true,
            ),
        );
        rows.add(
            &[self.t("only_when_op"), self.t("only_when_op_hint")],
            self.toggle(
                theme,
                self.t("only_when_op"),
                Some(self.t("only_when_op_hint")),
                d.only_when_op,
                Toggle::OnlyWhenOp,
                false,
            ),
        );

        rows.heading(self.t("sec_actions"));
        rows.add(
            &[
                self.t("chanserv_all"),
                self.t("chanserv_all_hint"),
                self.t("badge_affects_bans"),
            ],
            self.switch(
                theme,
                self.t("chanserv_all"),
                Some(self.t("chanserv_all_hint")),
                d.chanserv_all,
                Toggle::ChanServAll,
                false,
            )
            .danger(self.t("badge_affects_bans")),
        );

        rows.heading(self.t("sec_nicklist"));
        rows.add(
            &[self.t("nicklist_groups"), self.t("nicklist_groups_hint")],
            self.toggle(
                theme,
                self.t("nicklist_groups"),
                Some(self.t("nicklist_groups_hint")),
                d.nicklist_groups,
                Toggle::NicklistGroups,
                true,
            ),
        );

        rows.heading(self.t("sec_you"));
        rows.add(
            &[
                self.t("show_woggle"),
                self.t("show_woggle_hint"),
                self.t("badge_reconnect"),
            ],
            self.switch(
                theme,
                self.t("show_woggle"),
                Some(self.t("show_woggle_hint")),
                d.show_woggle,
                Toggle::ShowWoggle,
                true,
            )
            .note(self.t("badge_reconnect")),
        );

        rows.into_vec()
    }
}
