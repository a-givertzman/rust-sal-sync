//! Тесты функционала канала, используемого в cma-server, frdm-tools и sal-wear.
//!
//! Зачем: проверить, что замена kanal на другую библиотеку (например
//! crossbeam-channel) не ломает используемые возможности и не приводит к
//! блокировкам, а также зафиксировать отсутствие busy-wait в `recv_timeout`
//! (kanal issue #53).
//!
//! Тесты написаны против `crate::sync::channel` — слоя-обёртки sal-sync, а не
//! против kanal напрямую. При смене библиотеки меняется только обёртка,
//! тесты остаются. Места, где поведение библиотек различается, помечены
//! комментарием `ОТЛИЧИЕ БИБЛИОТЕК`.
//!
//! Покрываемый функционал (список используемых методов):
//!   - `unbounded` / `bounded`, `send` / `recv` (блокирующий), FIFO;
//!   - `recv_timeout`: возврат значения, `Timeout`, `Closed` (отправители удалены);
//!   - `recv_timeout` в простое не греет процессор (регрессия kanal#53);
//!   - `try_recv`: `Ok(Some)` / `Ok(None)` / `Err`;
//!   - `try_send`: успех, переполнение, закрытый канал;
//!   - `drain_into`, `len`, `is_empty`;
//!   - `close` / `is_closed` и фактический смысл `is_closed`;
//!   - `Clone` для `Sender` и `Receiver` (MPMC: клоны `Receiver` делят очередь);
//!   - бонус: `ServiceCycle::wait()` — тот же `recv_timeout` на канале-пустышке.
//!
//! ВАЖНО: тесты, измеряющие процессорное время, читают `/proc/thread-self/schedstat`
//! (Linux). Если файла нет — проверка CPU пропускается.

#[cfg(test)]
mod channel {
    use std::{
        sync::Once,
        thread,
        time::{Duration, Instant},
    };
    use debugging::session::{DebugSession, LogLevel};
    use sal_core::dbg::Dbg;
    use testing::stuff::max_test_duration::TestDuration;
    use crate::sync::channel::{self, RecvTimeoutError};

    ///
    static INIT: Once = Once::new();
    ///
    /// once called initialisation
    fn init_once() {
        INIT.call_once(|| {
            // implement your initialisation code to be called only once for current test file
        })
    }
    ///
    /// returns:
    ///  - ...
    fn init_each() -> () {}
    ///
    /// Процессорное время (в наносекундах), потреблённое текущим потоком.
    /// Linux: `/proc/thread-self/schedstat`, первое поле — время исполнения на CPU в нс.
    /// `None` — если файл недоступен (не Linux или ядро без CONFIG_SCHEDSTATS).
    fn thread_cpu_ns() -> Option<u64> {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }
    ///
    /// unbounded: сообщения доходят до получателя в порядке отправки (FIFO)
    #[test]
    fn unbounded_fifo() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.unbounded_fifo");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let sender = thread::spawn(move || {
            for i in 0..100 {
                s.send(i).unwrap();
            }
        });
        for i in 0..100 {
            let value = r.recv().unwrap();
            assert_eq!(value, i, "{dbg} | FIFO нарушен на шаге {i}");
        }
        sender.join().unwrap();
        test_duration.exit();
    }
    ///
    /// bounded: канал заданной ёмкости принимает ровно ёмкость сообщений, `len`/`is_empty` согласованы
    #[test]
    fn bounded_fifo() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.bounded_fifo");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::bounded::<u32>(4);
        assert!(r.is_empty(), "{dbg} | новый канал должен быть пуст");
        assert_eq!(r.len(), 0, "{dbg} | новый канал должен быть пуст");
        for i in 0..4 {
            s.send(i).unwrap();
        }
        assert_eq!(r.len(), 4, "{dbg} | в очереди должно быть 4 сообщения");
        assert!(!r.is_empty(), "{dbg} | очередь не должна быть пустой");
        for i in 0..4 {
            assert_eq!(r.recv().unwrap(), i, "{dbg} | FIFO нарушен на шаге {i}");
        }
        assert_eq!(r.len(), 0, "{dbg} | очередь должна опустеть");
        test_duration.exit();
    }
    ///
    /// Блокирующий `recv()` ждёт сообщение (как `worker.rs` в ThreadPool) и получает его
    #[test]
    fn recv_blocking_gets_message() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_blocking_gets_message");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let started = Instant::now();
        let sender = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            s.send(42).unwrap();
        });
        let value = r.recv().unwrap();
        let elapsed = started.elapsed();
        assert_eq!(value, 42, "{dbg} | получено неверное значение");
        assert!(elapsed >= Duration::from_millis(40), "{dbg} | recv() вернулся раньше отправки: {elapsed:?}");
        assert!(elapsed < Duration::from_millis(500), "{dbg} | recv() вернулся слишком поздно: {elapsed:?}");
        sender.join().unwrap();
        test_duration.exit();
    }
    ///
    /// Блокирующий `recv()` на канале без отправителей не висит, а возвращает ошибку
    #[test]
    fn recv_blocking_closed() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_blocking_closed");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        drop(s);
        let started = Instant::now();
        let result = r.recv();
        assert!(result.is_err(), "{dbg} | recv() на закрытом канале должен вернуть ошибку");
        assert!(started.elapsed() < Duration::from_millis(500), "{dbg} | recv() на закрытом канале не должен ждать");
        test_duration.exit();
    }
    ///
    /// `recv_timeout` возвращает значение, пришедшее до истечения таймаута (основной паттерн сервисов)
    #[test]
    fn recv_timeout_gets_value() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_timeout_gets_value");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let started = Instant::now();
        let sender = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            s.send(7).unwrap();
        });
        let value = r.recv_timeout(Duration::from_millis(500)).unwrap();
        let elapsed = started.elapsed();
        assert_eq!(value, 7, "{dbg} | получено неверное значение");
        assert!(elapsed >= Duration::from_millis(40), "{dbg} | вернулся раньше отправки: {elapsed:?}");
        assert!(elapsed < Duration::from_millis(400), "{dbg} | вернулся по таймауту, а не по событию: {elapsed:?}");
        sender.join().unwrap();
        test_duration.exit();
    }
    ///
    /// `recv_timeout` на пустом канале с живым отправителем ждёт ровно таймаут и возвращает `Timeout`
    #[test]
    fn recv_timeout_times_out() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_timeout_times_out");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (_s, r) = channel::unbounded::<u32>();
        let started = Instant::now();
        match r.recv_timeout(Duration::from_millis(100)) {
            Err(RecvTimeoutError::Timeout) => {}
            other => panic!("{dbg} | ожидался Timeout, получено: {other:?}"),
        }
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(90), "{dbg} | таймаут сработал раньше времени: {elapsed:?}");
        assert!(elapsed < Duration::from_millis(400), "{dbg} | таймаут сработал слишком поздно: {elapsed:?}");
        test_duration.exit();
    }
    ///
    /// `recv_timeout` при удалённых отправителях возвращает ошибку немедленно, не дожидаясь таймаута
    #[test]
    fn recv_timeout_closed() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_timeout_closed");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        drop(s);
        let started = Instant::now();
        match r.recv_timeout(Duration::from_secs(5)) {
            Err(RecvTimeoutError::Timeout) => panic!("{dbg} | закрытый канал не должен ждать таймаут"),
            Err(_) => {}
            Ok(value) => panic!("{dbg} | неожиданное значение: {value}"),
        }
        let elapsed = started.elapsed();
        assert!(elapsed < Duration::from_millis(200), "{dbg} | закрытый канал должен вернуться немедленно: {elapsed:?}");
        test_duration.exit();
    }
    ///
    /// `try_recv`: пусто с живым отправителем -> `Ok(None)`, есть сообщение -> `Ok(Some)`,
    /// отправители удалены или канал закрыт -> `Err`.
    /// Именно так `try_recv` используется в `api_cient/api_client.rs`, `infra/api_client.rs`, `ui_plot.rs`.
    #[test]
    fn try_recv_states() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.try_recv_states");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        assert!(matches!(r.try_recv(), Ok(None)), "{dbg} | пустой канал с живым отправителем -> Ok(None)");
        s.send(1).unwrap();
        assert!(matches!(r.try_recv(), Ok(Some(1))), "{dbg} | в очереди сообщение -> Ok(Some(1))");
        assert!(matches!(r.try_recv(), Ok(None)), "{dbg} | очередь опустела -> Ok(None)");
        drop(s);
        assert!(r.try_recv().is_err(), "{dbg} | отправители удалены и очередь пуста -> Err");
        // канал закрыт через close()
        let (s, r) = channel::unbounded::<u32>();
        s.close().unwrap();
        assert!(r.try_recv().is_err(), "{dbg} | закрытый канал -> Err");
        test_duration.exit();
    }
    ///
    /// `try_send`: успешная отправка; переполненный канал сообщение не принимает; закрытый канал -> ошибка.
    /// Используется в `vibro_adc.rs` (`let _ = api_link.try_send(sql);`)
    #[test]
    fn try_send_states() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.try_send_states");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        assert!(s.try_send(1).is_ok(), "{dbg} | unbounded try_send должен завершиться успешно");
        assert!(matches!(r.try_recv(), Ok(Some(1))), "{dbg} | сообщение не дошло");
        // ОТЛИЧИЕ БИБЛИОТЕК: kanal 0.1.1 возвращает Ok(false) при переполнении,
        // kanal 0.2 и crossbeam-channel — Err(Timeout/Full).
        // Проверяем только факт: второе сообщение в полный канал не попало.
        let (s, r) = channel::bounded::<u32>(1);
        assert!(s.try_send(1).is_ok(), "{dbg} | первое сообщение должно поместиться");
        let _ = s.try_send(2);
        assert_eq!(r.len(), 1, "{dbg} | переполненный канал не должен принимать второе сообщение");
        assert!(matches!(r.try_recv(), Ok(Some(1))), "{dbg} | первое сообщение должно остаться");
        // приёмник удалён
        let (s, r) = channel::unbounded::<u32>();
        drop(r);
        assert!(s.try_send(1).is_err(), "{dbg} | отправка в канал без приёмника должна вернуть ошибку");
        test_duration.exit();
    }
    ///
    /// `drain_into`: выгребает всё доступное в буфер (используется в `rope_deprecation.rs`)
    #[test]
    fn drain_into() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.drain_into");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        // пустой канал с живым отправителем
        let mut buf = Vec::with_capacity(r.len());
        assert_eq!(r.drain_into(&mut buf).unwrap(), 0, "{dbg} | пустой канал должен вернуть 0");
        assert!(buf.is_empty(), "{dbg} | буфер должен остаться пустым");
        // 5 сообщений
        for i in 0..5 {
            s.send(i).unwrap();
        }
        let mut buf = Vec::with_capacity(r.len());
        assert_eq!(r.drain_into(&mut buf).unwrap(), 5, "{dbg} | должно быть выгребено 5 сообщений");
        assert_eq!(buf, vec![0, 1, 2, 3, 4], "{dbg} | нарушен порядок сообщений");
        assert!(r.is_empty(), "{dbg} | очередь должна опустеть");
        // закрытый канал
        s.close().unwrap();
        assert!(r.drain_into(&mut buf).is_err(), "{dbg} | закрытый канал должен вернуть ошибку");
        test_duration.exit();
    }
    ///
    /// `len` / `is_empty` на `Sender` и `Receiver` (используются в `scaling.rs` и `ThreadPool::shutdown`)
    #[test]
    fn len_and_is_empty() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.len_and_is_empty");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        assert!(r.is_empty(), "{dbg} | новый канал должен быть пуст");
        assert_eq!(r.len(), 0, "{dbg} | новый канал должен быть пуст");
        assert!(s.is_empty(), "{dbg} | Sender::is_empty должен видеть пустой канал");
        for i in 0..3 {
            s.send(i).unwrap();
        }
        assert_eq!(r.len(), 3, "{dbg} | в очереди должно быть 3 сообщения");
        assert_eq!(s.len(), 3, "{dbg} | Sender::len должен видеть 3 сообщения");
        assert!(!r.is_empty(), "{dbg} | очередь не должна быть пустой");
        for i in 0..3 {
            assert_eq!(r.recv().unwrap(), i, "{dbg} | FIFO нарушен на шаге {i}");
        }
        assert!(r.is_empty(), "{dbg} | очередь должна опустеть");
        assert_eq!(r.len(), 0, "{dbg} | очередь должна опустеть");
        test_duration.exit();
    }
    ///
    /// `close`: закрывает канал на обеих сторонах, очищает очередь, повторный вызов -> ошибка
    #[test]
    fn close_semantics() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.close_semantics");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        s.send(1).unwrap();
        assert!(!s.is_closed(), "{dbg} | открытый канал не должен быть закрыт");
        assert!(!r.is_closed(), "{dbg} | открытый канал не должен быть закрыт");
        s.close().unwrap();
        assert!(s.is_closed(), "{dbg} | после close() Sender должен видеть канал закрытым");
        assert!(r.is_closed(), "{dbg} | после close() Receiver должен видеть канал закрытым");
        assert!(r.is_empty(), "{dbg} | close() должен очищать очередь");
        match r.recv_timeout(Duration::from_millis(100)) {
            Err(RecvTimeoutError::Timeout) => panic!("{dbg} | закрытый канал не должен ждать таймаут"),
            Err(_) => {}
            Ok(value) => panic!("{dbg} | после close() не должно быть сообщений, получено {value}"),
        }
        assert!(s.send(2).is_err(), "{dbg} | после close() отправка должна вернуть ошибку");
        assert!(r.try_recv().is_err(), "{dbg} | после close() try_recv должен вернуть ошибку");
        assert!(s.close().is_err(), "{dbg} | повторный close() должен вернуть ошибку");
        test_duration.exit();
    }
    ///
    /// Семантика `is_closed()`: это НЕ признак «отправитель удалён».
    /// kanal: is_closed() == (send_count == 0 && recv_count == 0), то есть true только
    /// после close() либо когда не осталось ни одного дескриптора.
    /// Важно: `ServiceExit::is_exiting()` в sal-sync построен на `recv.is_closed()`,
    /// поэтому после drop(ServiceExitHost) он НЕ становится true (см. отчёт по миграции).
    #[test]
    fn is_closed_is_not_disconnected() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.is_closed_is_not_disconnected");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let r2 = r.clone();
        drop(s);
        assert!(!r2.is_closed(), "{dbg} | kanal: после удаления отправителя is_closed() остаётся false");
        // при этом разрыв виден через try_recv / recv_timeout
        assert!(r2.try_recv().is_err(), "{dbg} | после удаления отправителя try_recv -> Err");
        drop(r);
        assert!(!r2.is_closed(), "{dbg} | kanal: is_closed() остаётся false, пока жив хоть один Receiver");
        test_duration.exit();
    }
    ///
    /// Клоны `Sender`: несколько отправителей, все сообщения доходят до получателя
    #[test]
    fn sender_clone() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.sender_clone");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let mut handles = Vec::new();
        for t in 0..3u32 {
            let s = s.clone();
            handles.push(thread::spawn(move || {
                for i in 0..10u32 {
                    s.send(t * 100 + i).unwrap();
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let mut received = Vec::new();
        while let Ok(Some(value)) = r.try_recv() {
            received.push(value);
        }
        received.sort();
        let expected: Vec<u32> = (0..3u32).flat_map(|t| (0..10u32).map(move |i| t * 100 + i)).collect();
        assert_eq!(received, expected, "{dbg} | потеряны или продублированы сообщения от клонов Sender");
        test_duration.exit();
    }
    ///
    /// Клоны `Receiver`: это MPMC (общая очередь, каждое сообщение достаётся ровно
    /// одному получателю), а не broadcast. На этом построены ThreadPool и ServiceExitHost.
    #[test]
    fn receiver_clone_shares_queue() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.receiver_clone_shares_queue");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(10));
        test_duration.run().unwrap();
        let (s, r) = channel::unbounded::<u32>();
        let mut handles = Vec::new();
        for _ in 0..2 {
            let r = r.clone();
            handles.push(thread::spawn(move || {
                let mut received = Vec::new();
                while received.len() < 10 {
                    received.push(r.recv().unwrap());
                }
                received
            }));
        }
        for i in 0..20u32 {
            s.send(i).unwrap();
        }
        let mut received = Vec::new();
        for h in handles {
            received.extend(h.join().unwrap());
        }
        received.sort();
        assert_eq!(received, (0..20u32).collect::<Vec<_>>(), "{dbg} | каждое сообщение должно достаться ровно одному из клонов Receiver");
        test_duration.exit();
    }
    ///
    /// РЕГРЕССИЯ kanal#53: `recv_timeout` в простое не должен греть процессор.
    ///
    /// Паттерн `ServiceCycle::new`: отправитель жив, но в канал никто не пишет;
    /// сервис в цикле вызывает `recv_timeout(100 мс)`.
    /// kanal 0.1.1: `Signal::wait_timeout` — busy-wait на `yield_now()`, 5 × 100 мс
    /// ожидания = ~500 мс процессорного времени.
    /// kanal 0.2 / crossbeam-channel: `thread::park_timeout`, единицы миллисекунд.
    #[test]
    fn recv_timeout_no_busy_wait() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_timeout_no_busy_wait");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(20));
        test_duration.run().unwrap();
        let Some(cpu_before) = thread_cpu_ns() else {
            log::warn!("{dbg} | /proc/thread-self/schedstat недоступен — проверка CPU пропущена");
            test_duration.exit();
            return;
        };
        let (_s, r) = channel::unbounded::<u32>();
        let started = Instant::now();
        for i in 0..5 {
            match r.recv_timeout(Duration::from_millis(100)) {
                Err(RecvTimeoutError::Timeout) => {}
                other => panic!("{dbg} | шаг {i}: ожидался Timeout, получено: {other:?}"),
            }
        }
        let wall = started.elapsed();
        let cpu = Duration::from_nanos(thread_cpu_ns().unwrap().saturating_sub(cpu_before));
        log::info!("{dbg} | ожидание {wall:?}, процессорное время {cpu:?}");
        test_duration.exit();
        assert!(wall >= Duration::from_millis(500), "{dbg} | цикл должен был ждать ~500 мс, ждал {wall:?}");
        // busy-wait даёт ~500 мс CPU; park_timeout — доли миллисекунды
        assert!(
            cpu < Duration::from_millis(50),
            "{dbg} | recv_timeout греет процессор: CPU {cpu:?} за ожидание {wall:?}",
        );
    }
    ///
    ///
    /// РЕГРЕССИЯ kanal#53, многопоточный вариант: 8 потоков в `recv_timeout(100 мс)`
    /// (как 8 сервисов cma-server в профиле).
    /// Каждый поток сам измеряет своё процессорное время (после join() поток
    /// пропадает из /proc/self/task, поэтому суммировать надо до выхода).
    /// Сумма не должна превышать 50% от времени ожидания: busy-wait даёт ~800%,
    /// park_timeout — единицы процентов.
    #[test]
    fn recv_timeout_no_busy_wait_many_threads() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("channel.recv_timeout_no_busy_wait_many_threads");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(20));
        test_duration.run().unwrap();
        if thread_cpu_ns().is_none() {
            log::warn!("{dbg} | /proc/thread-self/schedstat недоступен — проверка CPU пропущена");
            test_duration.exit();
            return;
        }
        let started = Instant::now();
        let mut handles = Vec::new();
        for _ in 0..8 {
            handles.push(thread::spawn(move || {
                let cpu_before = thread_cpu_ns().unwrap();
                let (_s, r) = channel::unbounded::<u32>();
                for _ in 0..3 {
                    match r.recv_timeout(Duration::from_millis(100)) {
                        Err(RecvTimeoutError::Timeout) => {}
                        other => panic!("ожидался Timeout, получено: {other:?}"),
                    }
                }
                thread_cpu_ns().unwrap().saturating_sub(cpu_before)
            }));
        }
        let mut cpu_ns = 0u64;
        for h in handles {
            cpu_ns += h.join().unwrap();
        }
        let wall = started.elapsed();
        let cpu = Duration::from_nanos(cpu_ns);
        log::info!("{dbg} | ожидание {wall:?}, суммарное процессорное время потоков {cpu:?}");
        test_duration.exit();
        // busy-wait: 8 потоков × 300 мс ≈ 2400 мс CPU при wall ≈ 300 мс (~800%)
        assert!(
            cpu < wall * 50 / 100,
            "{dbg} | 8 потоков в recv_timeout греют процессор: CPU {cpu:?} при ожидании {wall:?}",
        );
    }
}

///
/// `ServiceCycle::wait()` — тот же `recv_timeout` на канале, в который никто
/// не пишет (`ServiceCycle::new` создаёт `channel::unbounded()` и держит Sender в поле `s`).
/// В профиле cma-server `ServiceCycle::wait` давал 15.60% + 4.14% сэмплов.
#[cfg(test)]
mod service_cycle_wait {
    use std::{sync::Once, time::{Duration, Instant}};
    use debugging::session::{DebugSession, LogLevel};
    use sal_core::dbg::Dbg;
    use testing::stuff::max_test_duration::TestDuration;
    use crate::services::ServiceCycle;

    ///
    static INIT: Once = Once::new();
    ///
    /// once called initialisation
    fn init_once() {
        INIT.call_once(|| {})
    }
    ///
    /// returns:
    ///  - ...
    fn init_each() -> () {}
    ///
    /// Процессорное время (в наносекундах), потреблённое текущим потоком (Linux).
    fn thread_cpu_ns() -> Option<u64> {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .ok()?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }
    ///
    /// `ServiceCycle::wait()` в простое не должен греть процессор
    #[test]
    fn wait_no_busy_wait() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        let dbg = Dbg::own("service_cycle.wait_no_busy_wait");
        log::debug!("\n{}", dbg);
        let test_duration = TestDuration::new(&dbg, Duration::from_secs(20));
        test_duration.run().unwrap();
        let Some(cpu_before) = thread_cpu_ns() else {
            log::warn!("{dbg} | /proc/thread-self/schedstat недоступен — проверка CPU пропущена");
            test_duration.exit();
            return;
        };
        let mut cycle = ServiceCycle::new(&dbg, Duration::from_millis(100));
        let started = Instant::now();
        for _ in 0..5 {
            cycle.start();
            cycle.wait();
        }
        let wall = started.elapsed();
        let cpu = Duration::from_nanos(thread_cpu_ns().unwrap().saturating_sub(cpu_before));
        log::info!("{dbg} | ожидание {wall:?}, процессорное время {cpu:?}");
        test_duration.exit();
        assert!(wall >= Duration::from_millis(500), "{dbg} | цикл должен был ждать ~500 мс, ждал {wall:?}");
        assert!(
            cpu < Duration::from_millis(50),
            "{dbg} | ServiceCycle::wait греет процессор: CPU {cpu:?} за ожидание {wall:?}",
        );
    }
}
