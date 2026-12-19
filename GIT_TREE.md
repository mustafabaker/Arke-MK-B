# GIT TREE â€” Arke MK-B

## History (git log --graph)
```
* 100a1e09 (HEAD -> main, mkb/main) MK-B: remove upstream GitHub Actions workflows (they fail in this private fork without upstream secrets)
* 8638a607 MK-B: link arke-mkb into arke-app, add 'Open folder in OpenCode' command (Ctrl+Shift+P)
* 4e846d5a Docs: phase 0 progress (arke-mkb crate with 47 tests)
* 2f4b5f5e MK-B phase 0: arke-mkb crate (tags, saved searches, rules, share helpers, cloud AI request builders) with 47 tests
* 6dbbbcae Docs: use %USERPROFILE% instead of a personal path
* c3ab6302 Docs: final MK-B work state and vector logo
* a4fd9c5f Fix memory-status import and enable Win32_System_SystemInformation
* 2de91ba0 MK-B personal build: Arabic UI (partial), Arabic-aware search, low-memory caches, MK-B icon, update checks off by default
* 9b32d3f2 (tag: v0.14.0, origin/main, origin/HEAD) chore(release): 0.14.0 (#2050)
*   a8c1eecb Merge pull request #1938 from Koimsurai/feat/0.14
|\  
| * 1b4a0e76 feat(remote): sign in with a password typed in an FTP address
| * f1d3b2c9 docs(benchmarks): drop the stalled run, an error dialog not a time
| * b4249a08 docs(benchmarks): numbers with Microsoft Defender alone, on an ARM PC
| * 72d88972 docs(readme): delete, move, ZIP and network share measurements
| * c1e5327d (tag: v0.14.0-rc.2) fix(sizes): don't walk a folder while an operation deletes or moves it
| * 01e34dfa fix(home): Home from the other side of a split tab opens there
| * 45a2829b fix(views): a folder remembered without a size takes the default one
| * 32228aa9 fix(clipboard): paste Arke's own files without opening the clipboard
| * b7e29128 chore(app): a demo phone for screenshots, behind demo-devices
| * 79bc0fc6 docs(changeset): What's new highlights for 0.14
```

## Tracked tree (HEAD, 1553 files)
```
.cargo/  (1 files)
  config.toml
.changeset/  (1 files)
  README.md
.config/  (1 files)
  nextest.toml
.gitattributes
.githooks/  (1 files)
  commit-msg
.github/  (37 files)
  actions/  (2 files)
    install-inno-setup/  (1 files)
      action.yml
    linux-build-env/  (1 files)
      action.yml
  assets/  (18 files)
    context-menu.webp
    context-menu-dark.webp
    copy-compare.gif
    delete-compare.gif
    hero.webp
    hero-dark.webp
    layout-editor.webp
    layout-editor-dark.webp
    photos.webp
    photos-dark.webp
    quick-look.webp
    quick-look-dark.webp
    responsive.gif
    search-compare.gif
    split-view.webp
    split-view-dark.webp
    themes.webp
    themes-dark.webp
  close-stale.mjs
  close-stale.test.mjs
  comment-guard.mjs
  comment-guard.test.mjs
  dependabot.yml
  FUNDING.yml
  ISSUE_TEMPLATE/  (4 files)
    bug_report.yml
    config.yml
    feature_request.yml
    translation.yml
  perf/  (3 files)
    bench.ps1
    exe-size-budget
    exe-size-budget-thin
  release-notice.sh
  release-tag.sh
  top-requests.mjs
  top-requests.test.mjs
.gitignore
.typos.toml
about.hbs
about.toml
brand/  (3 files)
  mk-b.ico
  mk-b-256.png
  mk-b-logo.svg
Cargo.lock
Cargo.toml
CHANGELOG.md
CHANGELOG.zh-CN.md
CHANGELOG.zh-TW.md
clippy.toml
CONTRIBUTING.de.md
CONTRIBUTING.es.md
CONTRIBUTING.fr.md
CONTRIBUTING.ja.md
CONTRIBUTING.ko.md
CONTRIBUTING.md
CONTRIBUTING.pt-BR.md
CONTRIBUTING.ru.md
CONTRIBUTING.zh-CN.md
CONTRIBUTING.zh-TW.md
crates/  (1102 files)
  app/  (479 files)
    arke.rc
    assets/  (13 files)
      brand/  (5 files)
        arke.ico
        arke.svg
        arke-32.png
        arke-96.png
        arke-small.svg
      whats_new/  (8 files)
        archives.webp
        archives-dark.webp
        ftp.webp
        ftp-dark.webp
        menu-order.webp
        menu-order-dark.webp
        phones.webp
        phones-dark.webp
    build.rs
    Cargo.toml
    locales/  (8 files)
      browse.yml
      first_run.yml
      menus.yml
      network.yml
      operations.yml
      settings.yml
      trash.yml
      workspace.yml
    proptest-regressions/  (1 files)
      explorer/  (1 files)
        fold.txt
    src/  (454 files)
      api.rs
      api_host.rs
      app_windows.rs
      archive_password.rs
      assets.rs
      bench.rs
      bench_index.rs
      bench_list.rs
      brand.rs
      build_info.rs
      caption.rs
      check_listing.rs
      child_hosts.rs
      cli.rs
      cloud_places.rs
      commands.rs
      crashlog.rs
      demo_phone.rs
      disk_turns.rs
      drive_check.rs
      explorer.rs
      explorer/  (110 files)
        ahead.rs
        asked_sizes.rs
        bar_layout.rs
        bin_ask.rs
        checks.rs
        cloud.rs
        columns.rs
        compare.rs
        confirm.rs
        conflict_dialog.rs
        conflicts.rs
        copying.rs
        details.rs
        dimensions.rs
        dnd.rs
        dnd/  (3 files)
          hold.rs
          shortcut.rs
          writable.rs
        drop_policy.rs
        elevate.rs
        enter.rs
        events.rs
        extract_undo.rs
        facts.rs
        favorite_ops.rs
        filters.rs
        flow.rs
        fold.rs
        folder_view.rs
        frame.rs
        fresh.rs
        get_access.rs
        groups.rs
        icons.rs
        late_files.rs
        layout.rs
        length.rs
        list_ime.rs
        localized_names.rs
        markdown_view.rs
        marquee.rs
        menu.rs
        menu/  (15 files)
          access.rs
          archive.rs
          build.rs
          commands.rs
          drop_parts.rs
          keys.rs
          lazy.rs
          new_types.rs
          open_with.rs
          parts.rs
          recall.rs
          render.rs
          sample.rs
          side.rs
          windows_menu.rs
        navigation.rs
        op_view.rs
        ops.rs
        packed.rs
        paste_data.rs
        path_bar.rs
        path_edit.rs
        photos.rs
        photos/  (3 files)
          dates.rs
          layout.rs
          meta.rs
        preview.rs
        preview/  (10 files)
          folder_total.rs
          load.rs
          office.rs
          pane.rs
          pdf_pane.rs
          quick_look.rs
          select.rs
          text.rs
          video.rs
          zoom.rs
        reads.rs
        refresh_flash.rs
        restore_undo.rs
        scope.rs
        search.rs
        search_select.rs
        search_tokens.rs
        selection.rs
        selection_totals.rs
        shelf_ops.rs
        similar.rs
        sizes.rs
        sort_filter.rs
        sortopts.rs
        status_chip.rs
        status_total.rs
        toolbar.rs
        top_bar.rs
        tree.rs
        view.rs
        view/  (10 files)
          buttons.rs
          cells.rs
          context_bar.rs
          decor.rs
          flow.rs
          list.rs
          name_text.rs
          photo_scrubber.rs
          photos.rs
          toasts.rs
        viewopts.rs
      external.rs
      file_icons.rs
      finish_first.rs
      folder_views.rs
      follow_settings.rs
      frame_probe.rs
      fresh_redraw.rs
      global_hotkey.rs
      global_search.rs
      home.rs
      instance.rs
      key_reorder.rs
      layout.rs
      layout/  (1 files)
        marks.rs
      legacy_tools.rs
      lib.rs
      localized.rs
      locked_drives.rs
      main.rs
      media.rs
      media/  (1 files)
        cloud.rs
      media_budget.rs
      menu_layout.rs
      menu_names.rs
      menu_order.rs
      menu_pin_looks.rs
      menu_rows.rs
      mkb_actions.rs
      net_dialog.rs
      net_space.rs
      onboarding.rs
      op_center.rs
      op_news.rs
      op_queue.rs
      open_request.rs
      page_filter.rs
      palette.rs
      place_names.rs
      platform.rs
      platform/  (32 files)
        context_menu.rs
        hotkey.rs
        http.rs
        linux.rs
        linux/  (13 files)
          admin.rs
          clipboard.rs
          drag_out.rs
          file_ops.rs
          http.rs
          icons.rs
          instance.rs
          shell.rs
          sys.rs
          takeover.rs
          trash.rs
          tray.rs
          video.rs
        sys.rs
        takeover.rs
        tray.rs
        unported.rs
        unported/  (2 files)
          shell.rs
          sys.rs
        windows.rs
        windows/  (8 files)
          folder_com.rs
          folder_continue.rs
          folder_handler.rs
          machine_class.rs
          pipe.rs
          placeholders.rs
          remote_clip.rs
          remote_drop.rs
      plural.rs
      prefs.rs
      press_guard.rs
      properties.rs
      properties/  (10 files)
        archived.rs
        cards.rs
        commands.rs
        count.rs
        facts.rs
        hash.rs
        read.rs
        rename.rs
        view.rs
        window.rs
      quick_access.rs
      recycle_bin.rs
      recycle_bin/  (1 files)
        admin.rs
      redraw.rs
      remote_shell.rs
      remote_shell/  (4 files)
        archive_ops.rs
        phone.rs
        unpack.rs
        unpacking.rs
      resident.rs
      resident_service.rs
      saved_workspaces.rs
      search_history.rs
      session.rs
      settings.rs
      settings/  (1 files)
        read.rs
      shelf.rs
      shell.rs
      shell_host.rs
      shell_host/  (2 files)
        again.rs
        learned.rs
      spring.rs
      tests.rs
      tests/  (128 files)
        a11y_tree.rs
        archive_in.rs
        archive_out.rs
        archive_password.rs
        archives.rs
        arrange.rs
        blank_disc.rs
        check_over_thumbnail.rs
        click_parity.rs
        column_view.rs
        compress.rs
        confirm_keys.rs
        conflicts.rs
        context_menu.rs
        dialog_keys.rs
        dividers.rs
        drag_drop.rs
        drag_threshold.rs
        drive_check.rs
        edit_layout.rs
        elevate.rs
        expanded_more_options.rs
        external_programs.rs
        extract_queue.rs
        extract_undo.rs
        favorites.rs
        file_ops.rs
        finish_first.rs
        focus_back_by_size.rs
        folder_merge.rs
        folder_sizes.rs
        folder_views.rs
        follow_rename.rs
        idle.rs
        integration_api.rs
        item_decoration.rs
        keyboard_reach.rs
        known_folder_icons.rs
        layout_entry.rs
        lazy_submenus.rs
        list_inset.rs
        list_view.rs
        listing.rs
        live_preview_save.rs
        live_recycle.rs
        made_undo.rs
        menu_content.rs
        menu_customize.rs
        menu_parts.rs
        motion.rs
        network.rs
        notice_timeout.rs
        op_pause.rs
        open_ahead.rs
        open_many.rs
        ops_panel.rs
        page_filter.rs
        paste_data.rs
        path_bar.rs
        phone_writes.rs
        photo_wall.rs
        place_menus.rs
        place_names.rs
        popup_menus.rs
        preview_info.rs
        preview_media.rs
        preview_pane.rs
        preview_resave.rs
        preview_select.rs
        preview_shelf.rs
        preview_text.rs
        properties_card.rs
        properties_lost.rs
        properties_window.rs
        quick_look.rs
        quick_look_video.rs
        quiet_toasts.rs
        quiet_update.rs
        recycle_bin.rs
        redraw.rs
        remote.rs
        rename.rs
        rename_then_open.rs
        row_marquee.rs
        scale.rs
        screen.rs
        search.rs
        search_columns.rs
        search_select.rs
        settings_page.rs
        settings_reset.rs
        settings_search.rs
        shortcut_drop.rs
        side_menus.rs
        sidebar_home.rs
        sidebar_keys.rs
        sidebar_sections.rs
        sidebar_tree.rs
        similar_results.rs
        small_behaviors.rs
        sort_options.rs
        source_checks.rs
        startup.rs
        status_chip.rs
        stuck_drag.rs
        tab_drag.rs
        tab_menu.rs
        tab_strip.rs
        tabs.rs
        tabs_and_panes.rs
        tests_columns.rs
        tests_commands.rs
        tests_home_favorites.rs
        tests_home_keys.rs
        tests_onboarding.rs
        tests_quick_access.rs
        text_input_menu.rs
        thumbnails.rs
        title_bar_tabs.rs
        toast_layout.rs
        too_big_for_bin.rs
        top_bar.rs
        touch.rs
        views.rs
        virtual_drop.rs
        whats_new.rs
        windows.rs
        workspaces_more.rs
      texts.rs
      thumb_host.rs
      touch_hold.rs
      tray.rs
      ui_stall.rs
      uninstall.rs
      update.rs
      update_quiet.rs
      update_route.rs
      update_sig.rs
      video_host.rs
      whats_new.rs
      window_place.rs
      workspace.rs
      workspace/  (73 files)
        arrange.rs
        dialogs.rs
        drag_watch.rs
        edit_layout.rs
        events.rs
        follow_rename.rs
        fresh.rs
        grain.rs
        home_page.rs
        look.rs
        menu_editor.rs
        menuprefs.rs
        nav.rs
        pages.rs
        palette_overlay.rs
        panes.rs
        pindrop.rs
        place_rename.rs
        rail.rs
        recycle_page.rs
        render.rs
        report_page.rs
        report_page/  (1 files)
          diagnostics.rs
        requests.rs
        restore.rs
        saved.rs
        session_save.rs
        settings_panel.rs
        settings_panel/  (18 files)
          about.rs
          appearance.rs
          arrangement.rs
          backup.rs
          context_menu.rs
          exclude_box.rs
          files.rs
          general.rs
          registry.rs
          reset.rs
          rows.rs
          search.rs
          search_page.rs
          shortcuts.rs
          sorting.rs
          startup.rs
          tabs_sidebar.rs
          tiles.rs
        shelf_view.rs
        sidebar.rs
        sidebar/  (10 files)
          actions.rs
          favorites.rs
          layout.rs
          menu.rs
          pin_drag.rs
          sections.rs
          submenu.rs
          tabs.rs
          tiles.rs
          tree.rs
        sidebar_edge.rs
        sidebar_keys.rs
        tab_rename.rs
        tabdrag.rs
        tabghost.rs
        tabmove.rs
        tabs.rs
        tabstrip.rs
        title_bar.rs
        tooltips.rs
        uninstall_page.rs
        update_page.rs
        welcome.rs
        whats_new_page.rs
        whats_new_page/  (1 files)
          media.rs
  core/  (141 files)
    build.rs
    Cargo.toml
    data/  (2 files)
      pinyin.txt
      pinyin-more.txt
    locales/  (1 files)
      core.yml
    src/  (136 files)
      arabic.rs
      archive.rs
      archive/  (31 files)
        bsdtar.rs
        contents.rs
        dates.rs
        edit.rs
        libarchive.rs
        mark.rs
        rar_sums.rs
        records.rs
        sevenz.rs
        split.rs
        system.rs
        take.rs
        tests/  (17 files)
          dates.rs
          edit.rs
          fixtures/  (7 files)
            aes.7z
            aes.zip
            deflate64.zip
            lzma.zip
            zipcrypto.zip
            zstd.zip
            zstd-frames.zip
          flatten.rs
          formats.rs
          motw.rs
          parallel.rs
          sniff.rs
          split_sets.rs
          take.rs
          tree.rs
        zip_parallel.rs
        zstd.rs
      archive_fs.rs
      archive_path.rs
      archive_path/  (1 files)
        tests.rs
      archive_service.rs
      archive_service/  (1 files)
        tests.rs
      collate.rs
      compare.rs
      content.rs
      dirsize.rs
      entry.rs
      failure.rs
      fake.rs
      file_look.rs
      filetype.rs
      filter.rs
      folder_handler.rs
      folder_handler/  (1 files)
        machine.rs
      folder_pictures.rs
      folder_shortcut.rs
      format.rs
      frecency.rs
      fs.rs
      gzip.rs
      hash.rs
      history.rs
      index.rs
      index/  (17 files)
        build.rs
        merge.rs
        overlay.rs
        persist.rs
        search.rs
        sizes.rs
        storage.rs
        tests.rs
        tests/  (8 files)
          build.rs
          overlay.rs
          persist.rs
          search.rs
          sizes.rs
          speed.rs
          storage.rs
          tree.rs
        tree.rs
      index_query.rs
      index_service.rs
      index_service/  (19 files)
        cache.rs
        changes.rs
        checkpoint.rs
        folders.rs
        hot.rs
        journal.rs
        left_out.rs
        rebuild.rs
        search.rs
        tests.rs
        tests/  (9 files)
          build.rs
          cache.rs
          changes.rs
          checkpoint.rs
          folders.rs
          hot.rs
          journal.rs
          left_out.rs
          search.rs
      journal.rs
      lib.rs
      link.rs
      loader.rs
      media_info.rs
      model.rs
      name_words.rs
      net.rs
      once.rs
      path.rs
      pdf_text.rs
      photo_meta.rs
      pinyin.rs
      rank.rs
      remote.rs
      scrub.rs
      search.rs
      selection.rs
      service.rs
      service/  (2 files)
        ahead.rs
        watch_hub.rs
      site.rs
      sort.rs
      takeover.rs
      thumb_cache.rs
      thumbs.rs
      time.rs
      timeline.rs
      tree.rs
      tree_watch.rs
      typeahead.rs
      url_shortcut.rs
      verify.rs
      watches.rs
      wide.rs
      wildcard.rs
      winfs.rs
      winfs/  (2 files)
        by_handle.rs
        check.rs
  formats/  (13 files)
    Cargo.toml
    src/  (12 files)
      design.rs
      epub.rs
      exif.rs
      highlight.rs
      jxl.rs
      lib.rs
      markdown.rs
      office.rs
      photo_header.rs
      raw.rs
      text.rs
      text_lines.rs
  indexd/  (26 files)
    build.rs
    Cargo.toml
    src/  (24 files)
      changes.rs
      cli.rs
      client.rs
      install.rs
      lib.rs
      linux.rs
      linux/  (9 files)
        changelog.rs
        cli.rs
        client.rs
        fan.rs
        install.rs
        mounts.rs
        privacy.rs
        server.rs
        service.rs
      logger.rs
      main.rs
      mft.rs
      power.rs
      proto.rs
      sec.rs
      server.rs
      service.rs
      usn.rs
  lang/  (2 files)
    Cargo.toml
    src/  (1 files)
      lib.rs
  mkb/  (8 files)
    Cargo.toml
    src/  (7 files)
      ai.rs
      lib.rs
      rules.rs
      saved.rs
      share.rs
      store.rs
      tags.rs
  notes/  (2 files)
    Cargo.toml
    src/  (1 files)
      lib.rs
  platform/  (142 files)
    build.rs
    Cargo.toml
    src/  (140 files)
      disc.rs
      env_sync.rs
      error.rs
      hotkey.rs
      http.rs
      lib.rs
      linux.rs
      linux/  (46 files)
        admin.rs
        apps.rs
        bookmarks.rs
        clipboard.rs
        dav.rs
        desktop.rs
        desktop_entry.rs
        disks.rs
        env.rs
        ffprobe.rs
        file_actions.rs
        file_actions/  (2 files)
          caja.rs
          thunar.rs
        file_chooser.rs
        file_details.rs
        file_manager.rs
        file_manager_service.rs
        file_ops.rs
        folder_handler.rs
        gettext.rs
        gvfs_devices.rs
        http.rs
        icons.rs
        instance.rs
        links.rs
        locale.rs
        mime.rs
        mount_watch.rs
        mounts.rs
        open_files.rs
        os_release.rs
        pdf.rs
        recent.rs
        secrets.rs
        system.rs
        templates.rs
        terminal.rs
        thumbnailer.rs
        time.rs
        trash.rs
        tray.rs
        udisks.rs
        uri.rs
        user_dirs.rs
        x11_windows.rs
        xdg.rs
      locale.rs
      menu_handler.rs
      op_summary.rs
      paths.rs
      shell_new.rs
      takeover.rs
      tray.rs
      types.rs
      windows.rs
      windows/  (78 files)
        app_id.rs
        bin_evict.rs
        bin_usage.rs
        bitlocker.rs
        cloud.rs
        devnotify.rs
        diagnostics.rs
        dll.rs
        dragimage.rs
        e_hook.rs
        eject.rs
        elevation.rs
        env_sync.rs
        external_pipe.rs
        fast_copy.rs
        fast_move.rs
        fast_recycle.rs
        fileops.rs
        fileops/  (10 files)
          clipboard.rs
          drag.rs
          engine.rs
          lazy_clipboard.rs
          perform.rs
          recorder.rs
          recycle.rs
          recycle_bin.rs
          tests.rs
          undo.rs
        folder_access.rs
        folder_visit.rs
        hotkey.rs
        http.rs
        icons.rs
        inuse.rs
        jumplist.rs
        long_path.rs
        media_info.rs
        menu.rs
        menu/  (2 files)
          one.rs
          stuck.rs
        menu_parts.rs
        net.rs
        open_together.rs
        open_with.rs
        open_with_launcher.rs
        openinfolder.rs
        optical.rs
        packaged.rs
        pdf.rs
        picker.rs
        power.rs
        process.rs
        program_drop.rs
        purge.rs
        purge/  (2 files)
          access.rs
          walk.rs
        quick_access.rs
        recycle.rs
        redirection_guard.rs
        registry.rs
        share.rs
        shell_drop.rs
        shell_drop/  (2 files)
          fake_vm.rs
          paste_data.rs
        shell_new.rs
        shell_notify.rs
        stuck_io.rs
        system_report.rs
        takeover.rs
        taskbar_progress.rs
        text.rs
        to_explorer.rs
        tray.rs
        video.rs
        viewsite.rs
        virtual_drop.rs
        virtual_drop/  (2 files)
          reader.rs
          tests.rs
  remote/  (26 files)
    build.rs
    Cargo.toml
    locales/  (1 files)
      remote.yml
    src/  (23 files)
      creds.rs
      dav.rs
      error.rs
      ftp.rs
      ftp/  (1 files)
        listing.rs
      http.rs
      hub.rs
      hub/  (1 files)
        phone.rs
      known_hosts.rs
      lib.rs
      live_tests.rs
      mtp.rs
      redirect.rs
      routing.rs
      rsa_key.rs
      sftp.rs
      testing.rs
      testing_dav.rs
      testing_ftp.rs
      testing_mtp.rs
      wpd.rs
      wpd/  (2 files)
        bulk.rs
        change.rs
  ui/  (251 files)
    assets/  (216 files)
      files/  (82 files)
        android-l.svg
        android-s.svg
        app-l.svg
        app-s.svg
        archive-l.svg
        archive-s.svg
        audio-l.svg
        audio-s.svg
        blank-l.svg
        blank-s.svg
        cad-l.svg
        cad-s.svg
        calendar-l.svg
        calendar-s.svg
        code-l.svg
        code-s.svg
        config-l.svg
        config-s.svg
        contact-l.svg
        contact-s.svg
        csv-l.svg
        csv-s.svg
        database-l.svg
        database-s.svg
        data-l.svg
        data-s.svg
        disk-l.svg
        disk-s.svg
        doc-l.svg
        doc-s.svg
        ebook-l.svg
        ebook-s.svg
        font-l.svg
        font-s.svg
        installer-l.svg
        installer-s.svg
        key-l.svg
        key-s.svg
        layers-l.svg
        layers-s.svg
        library-l.svg
        library-s.svg
        link-l.svg
        link-s.svg
        log-l.svg
        log-s.svg
        mail-l.svg
        mail-s.svg
        markdown-l.svg
        markdown-s.svg
        model-l.svg
        model-s.svg
        partial-l.svg
        partial-s.svg
        pdf-l.svg
        pdf-s.svg
        photo-l.svg
        photo-s.svg
        playlist-l.svg
        playlist-s.svg
        raw-l.svg
        raw-s.svg
        registry-l.svg
        registry-s.svg
        script-l.svg
        script-s.svg
        sheet-l.svg
        sheet-s.svg
        slides-l.svg
        slides-s.svg
        subtitle-l.svg
        subtitle-s.svg
        text-l.svg
        text-s.svg
        torrent-l.svg
        torrent-s.svg
        unknown-l.svg
        unknown-s.svg
        vector-l.svg
        vector-s.svg
        video-l.svg
        video-s.svg
      icons/  (134 files)
        accent.svg
        arrow-left.svg
        arrow-right.svg
        arrow-up.svg
        bolt.svg
        calendar.svg
        camera.svg
        check.svg
        chevron-right.svg
        clock.svg
        close.svg
        cloud.svg
        cloud-error.svg
        cloud-fill.svg
        cloud-local.svg
        cloud-pinned.svg
        cloud-syncing.svg
        compare.svg
        copy.svg
        copy-path.svg
        cut.svg
        density.svg
        dimensions.svg
        drive.svg
        drive-fill.svg
        explorer.svg
        external.svg
        eye-off.svg
        feedback.svg
        file-ext.svg
        folder.svg
        folder-back.svg
        folder-front.svg
        folder-lg-back.svg
        folder-lg-front.svg
        folder-lg-lip.svg
        folder-lg-paper.svg
        folder-plus.svg
        font.svg
        ft-archive.svg
        ft-sheet.svg
        ft-slides.svg
        fullscreen.svg
        fullscreen-exit.svg
        globe.svg
        grip.svg
        history.svg
        image.svg
        info.svg
        kf-desktop.svg
        kf-desktop-fill.svg
        kf-documents.svg
        kf-documents-fill.svg
        kf-download.svg
        kf-download-fill.svg
        kf-glyph-desktop.svg
        kf-glyph-documents.svg
        kf-glyph-download.svg
        kf-glyph-music.svg
        kf-glyph-pictures.svg
        kf-glyph-videos.svg
        kf-home.svg
        kf-home-fill.svg
        kf-music.svg
        kf-music-fill.svg
        kf-pictures.svg
        kf-pictures-fill.svg
        kf-user.svg
        kf-user-fill.svg
        kf-videos.svg
        kf-videos-fill.svg
        lens.svg
        link.svg
        link-badge-arrow.svg
        link-badge-fill.svg
        link-badge-frame.svg
        lock.svg
        menu.svg
        more.svg
        net-drive.svg
        net-drive-fill.svg
        open.svg
        open-with.svg
        page-line.svg
        paste.svg
        pause.svg
        phone.svg
        phone-fill.svg
        pin.svg
        play-badge.svg
        plus.svg
        power.svg
        preview.svg
        redo.svg
        refresh.svg
        rename.svg
        restore.svg
        search.svg
        settings.svg
        shelf.svg
        sidebar.svg
        sort.svg
        split.svg
        subfolders.svg
        sun.svg
        tab-new.svg
        tab-open.svg
        tabs-side.svg
        tabs-top.svg
        terminal.svg
        terminal-fill.svg
        theme.svg
        trash.svg
        tray.svg
        uac-shield-base.svg
        uac-shield-blue.svg
        uac-shield-gold.svg
        undo.svg
        update.svg
        view-columns.svg
        view-flow.svg
        view-grid.svg
        view-list.svg
        view-photos.svg
        volume.svg
        volume-muted.svg
        win-close.svg
        window.svg
        window-start.svg
        win-max.svg
        win-min.svg
        win-restore.svg
        workspaces.svg
        zip.svg
    Cargo.toml
    src/  (34 files)
      a11y.rs
      assets.rs
      chrome.rs
      components.rs
      components/  (14 files)
        button.rs
        card.rs
        checkbox.rs
        dialog.rs
        dialog_buttons.rs
        dropdown.rs
        field.rs
        icon_button.rs
        keycap.rs
        link.rs
        menu_row.rs
        segmented.rs
        switch.rs
        toggle.rs
      file_art.rs
      keynav.rs
      lib.rs
      linux_popup.rs
      motion.rs
      other_popup.rs
      popup.rs
      popup/  (1 files)
        wayland.rs
      press.rs
      reorder.rs
      scrollbar.rs
      slider.rs
      splitter.rs
      text_input.rs
      theme.rs
      win_popup.rs
  video/  (6 files)
    Cargo.toml
    src/  (5 files)
      host.rs
      lib.rs
      protocol.rs
      ring.rs
      wire.rs
  video-host/  (6 files)
    Cargo.toml
    src/  (5 files)
      details.rs
      hardware.rs
      main.rs
      player.rs
      thumbnail.rs
deny.toml
docs/  (14 files)
  architecture.md
  benchmarks.md
  change-journal.md
  design.md
  faq.md
  faq.zh-CN.md
  features.md
  integration.md
  keyboard.md
  onboarding-presets.md
  README.md
  search.md
  system-changes.md
  what-arke-wont-do.md
installer/  (11 files)
  arke.iss
  wizard-100.bmp
  wizard-125.bmp
  wizard-150.bmp
  wizard-175.bmp
  wizard-200.bmp
  wizard-small-100.bmp
  wizard-small-125.bmp
  wizard-small-150.bmp
  wizard-small-175.bmp
  wizard-small-200.bmp
LICENSE
NOTICE
packaging/  (13 files)
  linux/  (13 files)
    build-deps.sh
    bundle.sh
    icons/  (3 files)
      arke-128.png
      arke-256.png
      arke-48.png
    install.sh
    io.github.koimsurai.Arke.metainfo.xml
    nfpm.yaml
    packaged-by/  (3 files)
      archlinux
      deb
      rpm
    README.md
    smoke-test.sh
PLAN_MK-B_v0.15.md
README.de.md
README.es.md
README.fr.md
README.ja.md
README.ko.md
README.md
README.pt-BR.md
README.ru.md
README.zh-CN.md
README.zh-TW.md
release.toml
rustfmt.toml
rust-toolchain.toml
SECURITY.md
third_party/  (310 files)
  accesskit_windows/  (15 files)
    Cargo.toml
    examples/  (1 files)
      hello_world.rs
    README.md
    src/  (12 files)
      adapter.rs
      context.rs
      filters.rs
      lib.rs
      node.rs
      subclass.rs
      tests/  (3 files)
        mod.rs
        simple.rs
        subclassed.rs
      text.rs
      util.rs
      window_handle.rs
  gpui-pre/  (106 files)
    build.rs
    Cargo.toml
    docs/  (2 files)
      contexts.md
      key_dispatch.md
    LICENSE-APACHE
    README.md
    resources/  (2 files)
      windows/  (2 files)
        gpui.manifest.xml
        gpui.rc
    src/  (98 files)
      _accessibility.rs
      _ownership_and_data_flow.rs
      action.rs
      app.rs
      app/  (8 files)
        async_context.rs
        bench_context.rs
        context.rs
        entity_map.rs
        headless_app_context.rs
        test_app.rs
        test_context.rs
        visual_test_context.rs
      arena.rs
      asset_cache.rs
      assets.rs
      bench.rs
      bounds_tree.rs
      color.rs
      colors.rs
      debug_overlay.rs
      element.rs
      elements/  (14 files)
        anchored.rs
        animation.rs
        canvas.rs
        container_query.rs
        deferred.rs
        div.rs
        image_cache.rs
        img.rs
        list.rs
        mod.rs
        surface.rs
        svg.rs
        text.rs
        uniform_list.rs
      executor.rs
      geometry.rs
      gestures.rs
      global.rs
      gpui.rs
      hot_reload.rs
      input.rs
      inspector.rs
      interactive.rs
      key_dispatch.rs
      keymap.rs
      keymap/  (2 files)
        binding.rs
        context.rs
      path_builder.rs
      path_winding.rs
      platform.rs
      platform/  (14 files)
        app_menu.rs
        keyboard.rs
        keystroke.rs
        layer_shell.rs
        platform_info.rs
        popup.rs
        scap_screen_capture.rs
        test.rs
        test/  (4 files)
          dispatcher.rs
          display.rs
          platform.rs
          window.rs
        threaded_dispatcher.rs
        visual_test.rs
      platform_scheduler.rs
      prelude.rs
      profiler.rs
      profiler/  (4 files)
        actions.rs
        hang.rs
        hang/  (1 files)
          monitor.rs
        journal.rs
      queue.rs
      randomized_element_tree.rs
      scene.rs
      seeds.rs
      shared_uri.rs
      spring.rs
      style.rs
      styled.rs
      subscription.rs
      svg_renderer.rs
      tab_stop.rs
      taffy.rs
      test.rs
      text_system.rs
      text_system/  (5 files)
        font_fallbacks.rs
        font_features.rs
        line.rs
        line_layout.rs
        line_wrapper.rs
      util.rs
      view.rs
      window.rs
      window/  (4 files)
        a11y.rs
        a11y/  (1 files)
          debug.rs
        native_view.rs
        prompts.rs
  gpui-pre-linux/  (32 files)
    Cargo.toml
    LICENSE-APACHE
    src/  (30 files)
      gpui_linux.rs
      linux.rs
      linux/  (28 files)
        dispatcher.rs
        display_connection.rs
        file_drag.rs
        headless.rs
        headless/  (1 files)
          window.rs
        keyboard.rs
        platform.rs
        power.rs
        system_notifications.rs
        text_system.rs
        wayland.rs
        wayland/  (8 files)
          client.rs
          clipboard.rs
          cursor.rs
          display.rs
          layer_shell.rs
          popup.rs
          serial.rs
          window.rs
        x11.rs
        x11/  (7 files)
          client.rs
          clipboard.rs
          display.rs
          drag_out.rs
          event.rs
          window.rs
          xim_handler.rs
        xdg_desktop_portal.rs
  gpui-pre-wgpu/  (11 files)
    Cargo.toml
    LICENSE-APACHE
    src/  (9 files)
      cosmic_text_system.rs
      gpui_wgpu.rs
      shaders.wgsl
      shaders_storage.wgsl
      shaders_subpixel.wgsl
      shaders_webgl.wgsl
      wgpu_atlas.rs
      wgpu_context.rs
      wgpu_renderer.rs
  gpui-pre-windows/  (31 files)
    build.rs
    Cargo.toml
    LICENSE-APACHE
    src/  (28 files)
      alpha_correction.hlsl
      clipboard.rs
      destination_list.rs
      dialog.rs
      direct_manipulation.rs
      direct_write.rs
      directx_atlas.rs
      directx_devices.rs
      directx_renderer.rs
      dispatcher.rs
      display.rs
      drop_effect.rs
      events.rs
      frame_gate.rs
      gpui_windows.rs
      keyboard.rs
      platform.rs
      shaders.hlsl
      system_menu.rs
      system_notifications.rs
      system_settings.rs
      touch.rs
      ui_activity.rs
      util.rs
      virtual_drop.rs
      vsync.rs
      window.rs
      wrapper.rs
  nucleo-matcher/  (19 files)
    Cargo.toml
    LICENSE
    README.md
    src/  (16 files)
      chars.rs
      chars/  (2 files)
        case_fold.rs
        normalize.rs
      config.rs
      debug.rs
      exact.rs
      fuzzy_greedy.rs
      fuzzy_optimal.rs
      lib.rs
      matrix.rs
      pattern.rs
      pattern/  (1 files)
        tests.rs
      prefilter.rs
      score.rs
      tests.rs
      utf32_str.rs
  patches/  (91 files)
    gpui-pre/  (33 files)
      0001-cargo-toml.patch
      0002-src-app-rs.patch
      0003-src-app-test-context-rs.patch
      0004-src-elements-div-rs.patch
      0005-src-elements-surface-rs.patch
      0006-src-gestures-rs.patch
      0007-src-platform-rs.patch
      0008-src-platform-test-platform-rs.patch
      0009-src-platform-test-window-rs.patch
      0010-src-scene-rs.patch
      0011-src-text-system-rs.patch
      0012-src-text-system-line-rs.patch
      0013-src-text-system-line-layout-rs.patch
      0014-src-text-system-line-wrapper-rs.patch
      0015-src-window-rs.patch
      0016-src-window-a11y-rs.patch
      0017-src-window-a11y-debug-rs.patch
      0018-window-controls-at-a-point.patch
      0019-show-maximized.patch
      0020-a11y-before-show.patch
      0021-place-popup.patch
      0021-window-input.patch
      0022-closed-while-drawing.patch
      0023-clipboard-types-and-activation-token.patch
      0024-file-drag-out.patch
      0025-linux-shared-frames.patch
      0026-file-drop-is-mouse-input.patch
      0027-size-once-shown.patch
      0028-key-event-is-held.patch
      0029-last-key-down-repeated.patch
      0030-pointer-left.patch
      removed.txt
      version.txt
    gpui-pre-linux/  (14 files)
      0001-src-linux-x11-client-rs.patch
      0002-src-linux-x11-window-rs.patch
      0003-wayland-popups.patch
      0004-wayland-logical-outputs.patch
      0005-clipboard-types-and-activation-token.patch
      0006-x11-window-class-at-creation.patch
      0007-x11-activation.patch
      0008-ime-follows-the-text-field.patch
      0009-file-drag-out.patch
      0010-x11-window-position.patch
      0011-x11-opaque-window-where-argb-stays-black.patch
      0012-x11-no-input-method-server-is-not-an-error.patch
      removed.txt
      version.txt
    gpui-pre-wgpu/  (5 files)
      0001-share-pipelines.patch
      0002-draw-shared-frames.patch
      0003-variable-fonts-at-the-weight-asked-for.patch
      removed.txt
      version.txt
    gpui-pre-windows/  (39 files)
      0001-cargo-toml.patch
      0002-src-destination-list-rs.patch
      0003-src-direct-manipulation-rs.patch
      0004-src-direct-write-rs.patch
      0005-src-directx-devices-rs.patch
      0006-src-directx-renderer-rs.patch
      0007-src-drop-effect-rs.patch
      0008-src-events-rs.patch
      0009-src-frame-gate-rs.patch
      0010-src-gpui-windows-rs.patch
      0011-src-platform-rs.patch
      0012-src-touch-rs.patch
      0013-src-util-rs.patch
      0014-src-virtual-drop-rs.patch
      0015-src-window-rs.patch
      0016-window-controls-at-a-point.patch
      0017-wm-paste.patch
      0018-mouse-exit.patch
      0019-show-maximized.patch
      0020-browser-back-forward.patch
      0021-pinch-wheel-ctrl.patch
      0022-window-move-syscommand.patch
      0023-dark-frame-by-build.patch
      0024-a11y-before-show.patch
      0025-accent-change.patch
      0026-revoke-drop-target.patch
      0027-image-tile-edges.patch
      0028-quitting-dispatch.patch
      0029-resize-on-draw.patch
      0030-ui-activity.patch
      0031-tasks-in-nested-loop.patch
      0032-minimized-maximized-window.patch
      0033-glyphs-of-their-font.patch
      0034-own-system-menu.patch
      0035-files-a-source-denies.patch
      0036-last-key-down-repeated.patch
      0037-exit-only-when-gone.patch
      removed.txt
      version.txt
  README.md
  xim-ctext/  (4 files)
    Cargo.toml
    README.md
    src/  (2 files)
      lib.rs
      main.rs
THIRD_PARTY_LICENSES.md
THIRD_PARTY_NOTICES.md
tools/  (17 files)
  check-commit-msg.sh
  genfiles/  (2 files)
    Cargo.toml
    src/  (1 files)
      main.rs
  genicon/  (2 files)
    Cargo.toml
    src/  (1 files)
      main.rs
  gen-pinyin.ps1
  uia-scan.ps1
  window-shots.ps1
  xtask/  (9 files)
    Cargo.toml
    i18n/  (1 files)
      from_files.tsv
    src/  (7 files)
      gpui_patches.rs
      i18n.rs
      i18n/  (4 files)
        add.rs
        checks.rs
        places.rs
        resw.rs
      main.rs
WORK_STATE.md
```
