// opendnp3 master for WYRM interop: reads an outstation (address 1024, as
// master 1) and prints every value it gets, sends commands from stdin.
//   master <port> [ca.pem cert.pem key.pem]   (connects to 127.0.0.1)
// stdout: "READY", "VAL <type> <index> <value> <flags> <time_ms>",
//         "CMD <task result> <command status>", "TASK <name> <result>"
// stdin:  "crob <i> <0|1>", "ao <i> <v>", "direct_ao <i> <v>", "freeze",
//         "integrity", "restart", "quit"
#include <opendnp3/ConsoleLogger.h>
#include <opendnp3/DNP3Manager.h>
#include <opendnp3/channel/PrintingChannelListener.h>
#include <opendnp3/logging/LogLevels.h>
#include <opendnp3/master/DefaultMasterApplication.h>
#include <opendnp3/master/ISOEHandler.h>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>

using namespace opendnp3;

static std::mutex out_lock;

template <class T> static void print(const char* ty, const ICollection<Indexed<T>>& values) {
    values.ForeachItem([ty](const Indexed<T>& v) {
        std::lock_guard<std::mutex> g(out_lock);
        std::cout << "VAL " << ty << " " << v.index << " " << +v.value.value << " "
                  << +v.value.flags.value << " " << v.value.time.value << std::endl;
    });
}

static void print_dbit(const ICollection<Indexed<DoubleBitBinary>>& values) {
    values.ForeachItem([](const Indexed<DoubleBitBinary>& v) {
        std::lock_guard<std::mutex> g(out_lock);
        std::cout << "VAL dbi " << v.index << " " << static_cast<int>(v.value.value) << " "
                  << +v.value.flags.value << " " << v.value.time.value << std::endl;
    });
}

struct Handler final : public ISOEHandler {
    void BeginFragment(const ResponseInfo&) override {}
    void EndFragment(const ResponseInfo&) override {}
    void Process(const HeaderInfo&, const ICollection<Indexed<Binary>>& v) override { print("bi", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<DoubleBitBinary>>& v) override { print_dbit(v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<Analog>>& v) override { print("ai", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<Counter>>& v) override { print("cnt", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<FrozenCounter>>& v) override { print("fcnt", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<BinaryOutputStatus>>& v) override { print("bo", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<AnalogOutputStatus>>& v) override { print("ao", v); }
    void Process(const HeaderInfo&, const ICollection<Indexed<OctetString>>&) override {}
    void Process(const HeaderInfo&, const ICollection<Indexed<TimeAndInterval>>&) override {}
    void Process(const HeaderInfo&, const ICollection<Indexed<BinaryCommandEvent>>&) override {}
    void Process(const HeaderInfo&, const ICollection<Indexed<AnalogCommandEvent>>&) override {}
    void Process(const HeaderInfo&, const ICollection<DNPTime>&) override {}
};

struct Task final : public ITaskCallback {
    explicit Task(std::string n) : name(std::move(n)) {}
    void OnStart() override {}
    void OnComplete(TaskCompletion result) override {
        std::lock_guard<std::mutex> g(out_lock);
        std::cout << "TASK " << name << " " << TaskCompletionSpec::to_human_string(result) << std::endl;
    }
    void OnDestroyed() override {}
    std::string name;
};

static void command_done(const ICommandTaskResult& r) {
    std::string status = "NONE";
    r.ForeachItem([&status](const CommandPointResult& p) {
        status = CommandStatusSpec::to_human_string(p.status);
    });
    std::lock_guard<std::mutex> g(out_lock);
    std::cout << "CMD " << TaskCompletionSpec::to_human_string(r.summary) << " " << status << std::endl;
}

int main(int argc, char* argv[]) {
    int port = argc > 1 ? std::stoi(argv[1]) : 20000;
    DNP3Manager manager(1, ConsoleLogger::Create());
    const auto levels = levels::NORMAL | levels::ALL_COMMS;
    std::shared_ptr<IChannel> channel;
    if (argc > 4) {
        channel = manager.AddTLSClient("client", levels, ChannelRetry::Default(),
                                       {IPEndpoint("127.0.0.1", port)}, "0.0.0.0",
                                       TLSConfig(argv[2], argv[3], argv[4]), PrintingChannelListener::Create());
    } else {
        channel = manager.AddTCPClient("client", levels, ChannelRetry::Default(),
                                       {IPEndpoint("127.0.0.1", port)}, "0.0.0.0",
                                       PrintingChannelListener::Create());
    }
    MasterStackConfig config;
    config.master.responseTimeout = TimeDuration::Seconds(2);
    config.link.LocalAddr = 1;
    config.link.RemoteAddr = 1024;
    auto handler = std::make_shared<Handler>();
    auto master = channel->AddMaster("master", handler, DefaultMasterApplication::Create(), config);
    auto integrity = master->AddClassScan(ClassField::AllClasses(), TimeDuration::Minutes(1), handler);
    master->Enable();
    {
        std::lock_guard<std::mutex> g(out_lock);
        std::cout << "READY" << std::endl;
    }
    auto task = [](const char* name) { return TaskConfig::With(std::make_shared<Task>(name)); };
    std::string line;
    while (std::getline(std::cin, line)) {
        std::istringstream in(line);
        std::string what;
        in >> what;
        if (what == "quit") break;
        if (what == "crob") {
            int i, on;
            in >> i >> on;
            master->SelectAndOperate(ControlRelayOutputBlock(on ? OperationType::LATCH_ON : OperationType::LATCH_OFF),
                                     static_cast<uint16_t>(i), command_done);
        } else if (what == "ao" || what == "direct_ao") {
            int i;
            float v;
            in >> i >> v;
            if (what == "ao")
                master->SelectAndOperate(AnalogOutputFloat32(v), static_cast<uint16_t>(i), command_done);
            else
                master->DirectOperate(AnalogOutputFloat32(v), static_cast<uint16_t>(i), command_done);
        } else if (what == "freeze") {
            master->PerformFunction("freeze", FunctionCode::IMMED_FREEZE, {Header::AllObjects(20, 0)}, task("freeze"));
        } else if (what == "integrity") {
            integrity->Demand();
        } else if (what == "restart") {
            master->Restart(RestartType::COLD, [](const RestartOperationResult& r) {
                std::lock_guard<std::mutex> g(out_lock);
                std::cout << "TASK restart " << TaskCompletionSpec::to_human_string(r.summary) << std::endl;
            });
        }
    }
    return 0;
}
