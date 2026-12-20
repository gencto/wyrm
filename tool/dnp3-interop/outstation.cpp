// opendnp3 outstation for WYRM interop: 10 points of each type, events with
// time, commands that move the outputs, stdin lines that change values.
//   outstation <port> [ca.pem cert.pem key.pem]   (listens on 127.0.0.1)
//   outstation dial:<port>                        (dials in to 127.0.0.1)
// stdin: "ai <i> <v> <time_ms>", "bi <i> <0|1> <time_ms>", "cnt <i> <v>", "quit"
#include <opendnp3/ConsoleLogger.h>
#include <opendnp3/DNP3Manager.h>
#include <opendnp3/channel/PrintingChannelListener.h>
#include <opendnp3/logging/LogLevels.h>
#include <opendnp3/outstation/DefaultOutstationApplication.h>
#include <opendnp3/outstation/ICommandHandler.h>
#include <opendnp3/outstation/UpdateBuilder.h>
#include <iostream>
#include <sstream>
#include <string>

using namespace opendnp3;

struct Handler final : public ICommandHandler {
    void Begin() override {}
    void End() override {}
    CommandStatus Select(const ControlRelayOutputBlock&, uint16_t i) override { return i < 10 ? CommandStatus::SUCCESS : CommandStatus::NOT_SUPPORTED; }
    CommandStatus Operate(const ControlRelayOutputBlock& c, uint16_t i, IUpdateHandler& h, OperateType) override {
        if (i >= 10) return CommandStatus::NOT_SUPPORTED;
        bool on = c.opType == OperationType::LATCH_ON || c.opType == OperationType::PULSE_ON || c.tcc == TripCloseCode::CLOSE;
        h.Update(BinaryOutputStatus(on, Flags(0x01)), i);
        std::cout << "OPERATE crob " << i << " " << (on ? 1 : 0) << std::endl;
        return CommandStatus::SUCCESS;
    }
    template <class T> CommandStatus sel(uint16_t i) { return i < 10 ? CommandStatus::SUCCESS : CommandStatus::NOT_SUPPORTED; }
    template <class T> CommandStatus op(const T& c, uint16_t i, IUpdateHandler& h) {
        if (i >= 10) return CommandStatus::NOT_SUPPORTED;
        h.Update(AnalogOutputStatus(c.value, Flags(0x01)), i);
        std::cout << "OPERATE ao " << i << " " << c.value << std::endl;
        return CommandStatus::SUCCESS;
    }
    CommandStatus Select(const AnalogOutputInt16&, uint16_t i) override { return sel<int>(i); }
    CommandStatus Operate(const AnalogOutputInt16& c, uint16_t i, IUpdateHandler& h, OperateType) override { return op(c, i, h); }
    CommandStatus Select(const AnalogOutputInt32&, uint16_t i) override { return sel<int>(i); }
    CommandStatus Operate(const AnalogOutputInt32& c, uint16_t i, IUpdateHandler& h, OperateType) override { return op(c, i, h); }
    CommandStatus Select(const AnalogOutputFloat32&, uint16_t i) override { return sel<int>(i); }
    CommandStatus Operate(const AnalogOutputFloat32& c, uint16_t i, IUpdateHandler& h, OperateType) override { return op(c, i, h); }
    CommandStatus Select(const AnalogOutputDouble64&, uint16_t i) override { return sel<int>(i); }
    CommandStatus Operate(const AnalogOutputDouble64& c, uint16_t i, IUpdateHandler& h, OperateType) override { return op(c, i, h); }
};

int main(int argc, char* argv[]) {
    std::string where = argc > 1 ? argv[1] : "20000";
    bool dial = where.rfind("dial:", 0) == 0;
    int port = std::stoi(dial ? where.substr(5) : where);
    DNP3Manager manager(1, ConsoleLogger::Create());
    std::shared_ptr<IChannel> channel;
    if (dial) {
        // dial in to a master that listens (a TCP client outstation)
        channel = manager.AddTCPClient("client", levels::NORMAL | levels::ALL_COMMS, ChannelRetry::Default(),
                                       std::vector<IPEndpoint>{IPEndpoint("127.0.0.1", port)}, "0.0.0.0",
                                       PrintingChannelListener::Create());
    } else if (argc > 4) {
        channel = manager.AddTLSServer("server", levels::NORMAL | levels::ALL_COMMS, ServerAcceptMode::CloseExisting,
                                       IPEndpoint("127.0.0.1", port), TLSConfig(argv[2], argv[3], argv[4]),
                                       PrintingChannelListener::Create());
    } else {
        channel = manager.AddTCPServer("server", levels::NORMAL | levels::ALL_COMMS, ServerAcceptMode::CloseExisting,
                                       IPEndpoint("127.0.0.1", port), PrintingChannelListener::Create());
    }
    DatabaseConfig db(10);
    for (auto& [i, p] : db.analog_input) { p.svariation = StaticAnalogVariation::Group30Var5; p.evariation = EventAnalogVariation::Group32Var7; p.deadband = 0; }
    for (auto& [i, p] : db.binary_input) { p.svariation = StaticBinaryVariation::Group1Var2; p.evariation = EventBinaryVariation::Group2Var2; }
    for (auto& [i, p] : db.counter) { p.evariation = EventCounterVariation::Group22Var5; }
    for (auto& [i, p] : db.frozen_counter) { p.svariation = StaticFrozenCounterVariation::Group21Var5; p.evariation = EventFrozenCounterVariation::Group23Var5; }
    for (auto& [i, p] : db.analog_output_status) { p.svariation = StaticAnalogOutputStatusVariation::Group40Var3; p.evariation = EventAnalogOutputStatusVariation::Group42Var7; p.deadband = 0; }
    OutstationStackConfig config(db);
    config.outstation.eventBufferConfig = EventBufferConfig::AllTypes(100);
    config.outstation.params.allowUnsolicited = true;
    config.link.LocalAddr = 1024;
    config.link.RemoteAddr = 1;
    config.link.KeepAliveTimeout = TimeDuration::Max();
    auto app = DefaultOutstationApplication::Create();
    auto outstation = channel->AddOutstation("outstation", std::make_shared<Handler>(), app, config);
    outstation->Enable();
    {
        // every point ONLINE with a first value (opendnp3 starts them RESTART)
        UpdateBuilder b;
        for (uint16_t i = 0; i < 10; ++i) {
            b.Update(Binary(false, Flags(0x01), app->Now()), i, EventMode::Suppress);
            b.Update(DoubleBitBinary(DoubleBit::DETERMINED_OFF, Flags(0x01), app->Now()), i, EventMode::Suppress);
            b.Update(Analog(0, Flags(0x01), app->Now()), i, EventMode::Suppress);
            b.Update(Counter(0, Flags(0x01), app->Now()), i, EventMode::Suppress);
            b.FreezeCounter(i, false, EventMode::Suppress);
            b.Update(BinaryOutputStatus(false, Flags(0x01), app->Now()), i, EventMode::Suppress);
            b.Update(AnalogOutputStatus(0, Flags(0x01), app->Now()), i, EventMode::Suppress);
        }
        outstation->Apply(b.Build());
    }
    std::cout << "READY" << std::endl;
    std::string line;
    while (std::getline(std::cin, line)) {
        std::istringstream in(line);
        std::string what; in >> what;
        if (what == "quit") break;
        UpdateBuilder b;
        if (what == "ai") { int i; double v; uint64_t t; in >> i >> v >> t; b.Update(Analog(v, Flags(0x01), DNPTime(t, TimestampQuality::SYNCHRONIZED)), i); }
        else if (what == "bi") { int i, v; uint64_t t; in >> i >> v >> t; b.Update(Binary(v != 0, Flags(0x01), DNPTime(t, TimestampQuality::SYNCHRONIZED)), i); }
        else if (what == "cnt") { int i; uint32_t v; in >> i >> v; b.Update(Counter(v, Flags(0x01), app->Now()), i); }
        else continue;
        outstation->Apply(b.Build());
        std::cout << "APPLIED " << line << std::endl;
    }
    return 0;
}
